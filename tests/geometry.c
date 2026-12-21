// SPDX-License-Identifier: GPL-3.0-only
#define _GNU_SOURCE
#include "xdg-shell.h"
#include <assert.h>
#include <poll.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static struct wl_compositor *comp;
static struct wl_shm *shm;
static struct xdg_wm_base *shell;
static struct wl_surface *surface;
static int width = 560, height = 390;

static void draw(void) {
    int fd = memfd_create("probe", MFD_CLOEXEC);
    int size = width * height * 4;
    assert(fd >= 0 && ftruncate(fd, size) == 0);
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, size);
    struct wl_buffer *buffer = wl_shm_pool_create_buffer(
        pool, 0, width, height, width * 4, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
    wl_surface_attach(surface, buffer, 0, 0);
    wl_surface_damage(surface, 0, 0, width, height);
    wl_surface_commit(surface);
    wl_buffer_destroy(buffer);
    printf("%dx%d\n", width, height);
    fflush(stdout);
}

static void configure(void *data, struct xdg_surface *s, uint32_t serial) {
    xdg_surface_ack_configure(s, serial);
    draw();
}
static void resize(void *data, struct xdg_toplevel *t, int32_t w, int32_t h,
                   struct wl_array *states) {
    if (w && h) {
        width = w;
        height = h;
    }
}
static void ping(void *data, struct xdg_wm_base *wm, uint32_t serial) {
    xdg_wm_base_pong(wm, serial);
}
static void global(void *data, struct wl_registry *r, uint32_t id,
                   const char *name, uint32_t version) {
    if (!strcmp(name, "wl_compositor"))
        comp = wl_registry_bind(r, id, &wl_compositor_interface, 1);
    if (!strcmp(name, "wl_shm"))
        shm = wl_registry_bind(r, id, &wl_shm_interface, 1);
    if (!strcmp(name, "xdg_wm_base"))
        shell = wl_registry_bind(r, id, &xdg_wm_base_interface, 1);
}

int main(void) {
    struct wl_display *d = wl_display_connect(NULL);
    assert(d);
    struct wl_registry_listener globals = {.global = global};
    struct xdg_wm_base_listener wm = {.ping = ping};
    struct xdg_surface_listener events = {.configure = configure};
    struct xdg_toplevel_listener sizes = {.configure = resize};
    wl_registry_add_listener(wl_display_get_registry(d), &globals, NULL);
    wl_display_roundtrip(d);
    assert(shell && comp && shm);
    xdg_wm_base_add_listener(shell, &wm, NULL);
    surface = wl_compositor_create_surface(comp);
    struct xdg_surface *s = xdg_wm_base_get_xdg_surface(shell, surface);
    xdg_surface_add_listener(s, &events, NULL);
    xdg_toplevel_add_listener(xdg_surface_get_toplevel(s), &sizes, NULL);
    wl_surface_commit(surface);
    struct pollfd fds[] = {{wl_display_get_fd(d), POLLIN}, {0, POLLIN}};
    while (wl_display_flush(d) >= 0 && poll(fds, 2, -1) > 0) {
        if (fds[0].revents && wl_display_dispatch(d) < 0) break;
        if (fds[1].revents) {
            if (getchar() == EOF) break;
            width = 710;
            height = 440;
            draw();
        }
    }
    return 1;
}
