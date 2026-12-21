// SPDX-License-Identifier: GPL-3.0-only
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <stdio.h>
#include <unistd.h>
int main() {
    Display *d = XOpenDisplay(NULL);
    if (!d)
        return 2;
    Window w =
        XCreateSimpleWindow(d, DefaultRootWindow(d), 0, 0, 440, 353, 0, 0, 0);
    unsigned long e[] = {20, 20, 13, 40};
    XChangeProperty(d, w, XInternAtom(d, "_GTK_FRAME_EXTENTS", False),
                    XA_CARDINAL, 32, PropModeReplace, (void *)e, 4);
    XMapWindow(d, w);
    XSync(d, False);
    sleep(1);
    for (int i = 0; i < 3; i++) {
        XResizeWindow(d, w, 500 + i, 360 + i);
        XSync(d, False);
        usleep(450000);
        XWindowAttributes a;
        XGetWindowAttributes(d, w, &a);
        printf("%dx%d\n", a.width, a.height);
        if (a.width != 500 + i || a.height != 360 + i)
            return 3;
    }
}
