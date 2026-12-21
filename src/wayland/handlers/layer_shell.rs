// SPDX-License-Identifier: GPL-3.0-only

use crate::{shell::PendingLayer, utils::prelude::*};
use smithay::{
    desktop::{LayerSurface, PopupKind, WindowSurfaceType, layer_map_for_output},
    output::Output,
    reexports::wayland_server::protocol::wl_output::WlOutput,
    wayland::shell::{
        wlr_layer::{
            Layer, LayerSurface as WlrLayerSurface, WlrLayerShellHandler, WlrLayerShellState,
        },
        xdg::PopupSurface,
    },
};

/// Where a new layer surface goes.
#[derive(Debug, PartialEq)]
enum LayerPlacement {
    /// No output asked for: the active one.
    Active,
    On(Output),
    /// The output asked for is gone or no longer shown.
    Gone,
}

/// `requested` is `None` when the client named no output, and `Some(None)` when the
/// output it named no longer exists.
fn place_layer(
    requested: Option<Option<Output>>,
    shown: impl Fn(&Output) -> bool,
) -> LayerPlacement {
    match requested {
        None => LayerPlacement::Active,
        Some(Some(output)) if shown(&output) => LayerPlacement::On(output),
        Some(_) => LayerPlacement::Gone,
    }
}

impl WlrLayerShellHandler for State {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.common.layer_shell_state
    }

    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        wl_output: Option<WlOutput>,
        _layer: Layer,
        namespace: String,
    ) {
        let mut shell = self.common.shell.write();
        let seat = shell.seats.last_active().clone();
        let requested = wl_output.as_ref().map(Output::from_resource);
        let output = match place_layer(requested, |output| shell.outputs().any(|o| o == output)) {
            LayerPlacement::Active => seat.active_output(),
            LayerPlacement::On(output) => output,
            LayerPlacement::Gone => {
                // Its output went away before the surface was made: placed elsewhere, it
                // would never be closed, and a client with a surface per output shows two.
                std::mem::drop(shell);
                surface.send_close();
                return;
            }
        };
        shell.pending_layers.push(PendingLayer {
            surface: LayerSurface::new(surface, namespace),
            output,
            seat,
        });
    }

    fn new_popup(&mut self, _parent: WlrLayerSurface, popup: PopupSurface) {
        self.common
            .shell
            .read()
            .unconstrain_popup(&PopupKind::from(popup.clone()));

        if let Err(err) = popup.send_configure() {
            tracing::warn!("Unable to configure popup. {err:?}",);
        } else {
            self.common
                .popups
                .track_popup(PopupKind::from(popup))
                .unwrap();
        }
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        let mut shell = self.common.shell.write();
        let maybe_output = shell
            .outputs()
            .find(|o| {
                let map = layer_map_for_output(o);
                map.layer_for_surface(surface.wl_surface(), WindowSurfaceType::TOPLEVEL)
                    .is_some()
            })
            .cloned();

        if let Some(output) = maybe_output {
            {
                let mut map = layer_map_for_output(&output);
                let layer = map
                    .layer_for_surface(surface.wl_surface(), WindowSurfaceType::TOPLEVEL)
                    .unwrap()
                    .clone();
                map.unmap_layer(&layer);
            }

            shell.workspaces.recalculate();

            self.backend.schedule_render(&output);
        }
    }
}

#[cfg(test)]
mod placement_tests {
    use super::{LayerPlacement, place_layer};
    use smithay::output::{Output, PhysicalProperties, Subpixel};

    fn output(name: &str) -> Output {
        Output::new(
            name.into(),
            PhysicalProperties {
                size: (600, 340).into(),
                subpixel: Subpixel::Unknown,
                make: String::new(),
                model: String::new(),
                serial_number: String::new(),
            },
        )
    }

    #[test]
    fn a_surface_without_an_output_goes_to_the_active_one() {
        assert_eq!(place_layer(None, |_| true), LayerPlacement::Active);
    }

    #[test]
    fn a_surface_goes_on_the_shown_output_it_names() {
        let dp = output("DP-1");
        assert_eq!(
            place_layer(Some(Some(dp.clone())), |o| *o == dp),
            LayerPlacement::On(dp)
        );
    }

    #[test]
    fn a_surface_for_a_gone_output_is_closed_not_moved() {
        assert_eq!(place_layer(Some(None), |_| true), LayerPlacement::Gone);
    }

    #[test]
    fn a_surface_for_an_output_no_longer_shown_is_closed() {
        let unplugged = output("DP-2");
        let shown = output("DP-1");
        assert_eq!(
            place_layer(Some(Some(unplugged)), |o| *o == shown),
            LayerPlacement::Gone
        );
    }
}
