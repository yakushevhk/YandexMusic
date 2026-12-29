/* Minimal X11 compositor-selection helper for the isolated evidence Xvfb.
 * It owns _NET_WM_CM_S0 and advertises _GTK_FRAME_EXTENTS in _NET_SUPPORTED
 * so GPUI applications (the Rust reference) take the same client-decorated
 * 20 px shadow-frame path as in the original reference capture environment.
 * It does not composite pixels; the apps paint opaque frames themselves. */
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

int main(void) {
    Display *d = XOpenDisplay(NULL);
    if (!d) {
        fprintf(stderr, "dummy_compositor: cannot open display\n");
        return 1;
    }
    Window root = DefaultRootWindow(d);
    Atom cm = XInternAtom(d, "_NET_WM_CM_S0", False);
    Atom supported = XInternAtom(d, "_NET_SUPPORTED", False);
    Atom gtkfe = XInternAtom(d, "_GTK_FRAME_EXTENTS", False);
    Atom actual;
    int format;
    unsigned long n = 0, after = 0;
    unsigned char *data = NULL;
    XGetWindowProperty(d, root, supported, 0, 4096, False, XA_ATOM,
                       &actual, &format, &n, &after, &data);
    int found = 0;
    if (data) {
        Atom *old = (Atom *)data;
        for (unsigned long i = 0; i < n; i++) {
            if (old[i] == gtkfe) found = 1;
        }
    }
    if (!found) {
        Atom *list = (Atom *)malloc((n + 1) * sizeof(Atom));
        if (!list) return 2;
        if (data) {
            Atom *old = (Atom *)data;
            for (unsigned long i = 0; i < n; i++) list[i] = old[i];
        }
        list[n] = gtkfe;
        XChangeProperty(d, root, supported, XA_ATOM, 32, PropModeReplace,
                        (unsigned char *)list, (int)(n + 1));
        free(list);
    }
    if (data) XFree(data);
    Window owner = XCreateSimpleWindow(d, root, 0, 0, 1, 1, 0, 0, 0);
    XSetSelectionOwner(d, cm, owner, CurrentTime);
    XFlush(d);
    for (;;) sleep(60);
}
