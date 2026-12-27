/*
 * What Auri does to a program's controls, and what is where on the screen:
 * the focus put on an object (the input of its thread joined to this one's
 * for a moment, as Windows lets a screen reader), an object pressed, the
 * place of an item, the object at a point, and the window of the X server's
 * window Wine shows it in.
 */
#include "access.h"

#include <commctrl.h>

/* An item of a list, a tree or a tab list chosen, as clicking it chooses it. */
static int choose(access_object o) {
	HWND w = o.window;
	if (access_is_list(w)) {
		LONG style = GetWindowLongW(w, GWL_STYLE);
		if (access_ask(w, (style & (LBS_MULTIPLESEL | LBS_EXTENDEDSEL)) ? LB_SETCARETINDEX : LB_SETCURSEL, (WPARAM)(o.item - 1), 0) == LB_ERR) {
			return 0;
		}
		/* The program is told the choice changed, as a click tells it: setting it does not. Of a list of
		 * several choices only the item with the caret moved, and nothing is chosen. */
		HWND parent = GetParent(w);
		if ((style & LBS_NOTIFY) && !(style & (LBS_MULTIPLESEL | LBS_EXTENDEDSEL)) && parent) {
			SendMessageTimeoutW(parent, WM_COMMAND, MAKEWPARAM(GetDlgCtrlID(w), LBN_SELCHANGE), (LPARAM)w, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, NULL);
		}
		return 1;
	}
	if (access_class_is(w, WC_TREEVIEWW)) {
		return access_ask(w, TVM_SELECTITEM, TVGN_CARET, (LPARAM)o.item) > 0;
	}
	if (access_class_is(w, WC_TABCONTROLW)) {
		/* The focus on a tab chooses it, and tells the program, as a click does. */
		access_ask(w, TCM_SETCURFOCUS, (WPARAM)(o.item - 1), 0);
		return access_ask(w, TCM_GETCURSEL, 0, 0) == o.item - 1;
	}
	if (access_class_is(w, WC_LISTVIEWW)) {
		remote r;
		int done = 0;
		if (remote_open(w, &r)) {
			done = list_view_choose(&r, w, (int)o.item - 1);
			remote_close(&r);
		}
		return done;
	}
	return 0;
}

int access_grab_focus(access_object o) {
	HWND w = o.window;
	/* An object of a window's own takes the focus as it says; the window first, to be in front. */
	if (access_is_msaa(o)) {
		return access_grab_focus((access_object){w, 0}) && access_msaa_grab_focus(o);
	}
	if (!IsWindow(w) || !IsWindowVisible(w) || !IsWindowEnabled(w)) {
		return 0;
	}
	DWORD theirs = GetWindowThreadProcessId(w, NULL), ours = GetCurrentThreadId();
	/* Joined to a program's thread, the focus is given with messages that wait for it as long as it hangs: one that
	 * does not answer now is not given it. */
	DWORD_PTR unused = 0;
	if (theirs != ours && !SendMessageTimeoutW(w, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &unused)) {
		return 0;
	}
	int joined = theirs != ours && AttachThreadInput(ours, theirs, TRUE);
	HWND root = GetAncestor(w, GA_ROOT);
	if (root && GetForegroundWindow() != root) {
		SetForegroundWindow(root);
	}
	SetFocus(w);
	if (joined) {
		AttachThreadInput(ours, theirs, FALSE);
	}
	if (o.item && !choose(o)) {
		return 0;
	}
	/* A page gives the focus on to the browser's windows inside it. */
	HWND now = access_thread_focus(w);
	return now == w || (access_is_page(w) && access_page_of(now) == w);
}

int access_activate(access_object o) {
	HWND w = o.window;
	if (access_is_msaa(o) || (!o.item && access_has_msaa(w))) {
		return access_msaa_activate(o);
	}
	if (!o.item && access_class_is(w, L"Button")) {
		/* Posted: a click that opens a dialog does not hold the host until it closes. */
		return PostMessageW(w, BM_CLICK, 0, 0);
	}
	if (!o.item && access_is_combo(w)) {
		/* Its list opened, or closed. */
		LRESULT open = access_ask(w, CB_GETDROPPEDSTATE, 0, 0);
		return open != -1 && access_ask(w, CB_SHOWDROPDOWN, !open, 0) != -1;
	}
	if (o.item && access_has_items(w)) {
		if (!access_grab_focus(o)) {
			return 0;
		}
		/* An item of a tree that has items under it is opened, or closed. */
		if (access_class_is(w, WC_TREEVIEWW) && access_tree_next(w, TVGN_CHILD, o.item)) {
			access_ask(w, TVM_EXPAND, TVE_TOGGLE, (LPARAM)o.item);
		}
		return 1;
	}
	return 0;
}

/* The client area's corners on the screen. */
static void to_screen(HWND w, RECT *area) {
	MapWindowPoints(w, NULL, (POINT *)area, 2);
}

int access_item_area(HWND w, int64_t item, RECT *out) {
	RECT area = {0};
	int found = 0;
	if (access_is_msaa((access_object){w, item})) {
		return access_msaa_area((access_object){w, item}, out);
	}
	if (access_is_list(w)) {
		/* Wine carries a list box's rectangle between processes; it answers 0 for an item scrolled out of
		 * sight, whose rectangle is where it lies all the same. */
		found = access_ask(w, LB_GETITEMRECT, (WPARAM)(item - 1), (LPARAM)&area) != LB_ERR;
	} else if (access_has_items(w) || access_class_is(w, STATUSCLASSNAMEW)) {
		remote r;
		if (!remote_open(w, &r)) {
			return 0;
		}
		if (access_class_is(w, WC_TREEVIEWW)) {
			/* The item is put where the rectangle is to come; its text alone. */
			uint64_t asked[2] = {(uint64_t)item, 0};
			uint32_t asked32[4] = {(uint32_t)item, 0, 0, 0};
			found = (r.wide ? remote_call(&r, w, TVM_GETITEMRECT, TRUE, asked, sizeof(asked), &area) : remote_call(&r, w, TVM_GETITEMRECT, TRUE, asked32, sizeof(asked32), &area)) > 0;
		} else {
			RECT bounds = {LVIR_BOUNDS, 0, 0, 0};
			UINT message = access_class_is(w, WC_LISTVIEWW) ? LVM_GETITEMRECT : access_class_is(w, WC_TABCONTROLW) ? TCM_GETITEMRECT : SB_GETRECT;
			found = remote_call(&r, w, message, (WPARAM)(item - 1), &bounds, sizeof(bounds), &area) > 0;
		}
		remote_close(&r);
	}
	if (!found || area.right <= area.left || area.bottom <= area.top) {
		return 0;
	}
	to_screen(w, &area);
	*out = area;
	return 1;
}

static int is_group_box(HWND w) {
	return access_class_is(w, L"Button") && (GetWindowLongW(w, GWL_STYLE) & BS_TYPEMASK) == BS_GROUPBOX;
}

/* The child of `w` at a point of the screen: not one that is hidden, and a control in a group box rather than the box. */
static HWND child_at(HWND w, POINT at) {
	HWND box = NULL;
	for (HWND child = GetWindow(w, GW_CHILD); child; child = GetWindow(child, GW_HWNDNEXT)) {
		RECT area;
		if (!IsWindowVisible(child) || !GetWindowRect(child, &area) || !PtInRect(&area, at)) {
			continue;
		}
		if (!is_group_box(child)) {
			return child;
		}
		box = box ? box : child;
	}
	return box;
}

/* The item of `w` at a point of the screen; 0 when none is. */
static int64_t item_at(HWND w, POINT at) {
	POINT p = at;
	ScreenToClient(w, &p);
	if (access_is_list(w)) {
		LRESULT found = access_ask(w, LB_ITEMFROMPOINT, 0, MAKELPARAM(p.x, p.y));
		return found != -1 && !HIWORD(found) ? (int64_t)LOWORD(found) + 1 : 0;
	}
	if (!access_has_items(w)) {
		return 0;
	}
	remote r;
	if (!remote_open(w, &r)) {
		return 0;
	}
	/* Each kind's question: the point first, then what is told back. */
	struct {
		POINT at;
		UINT flags;
		uint32_t rest[5];
	} hit = {p, 0, {0}};
	int64_t item = 0;
	if (access_class_is(w, WC_TREEVIEWW)) {
		LRESULT found = remote_call(&r, w, TVM_HITTEST, 0, &hit, sizeof(hit), NULL);
		item = found == -1 ? 0 : (int64_t)found;
	} else {
		UINT message = access_class_is(w, WC_LISTVIEWW) ? LVM_HITTEST : TCM_HITTEST;
		LRESULT found = remote_call(&r, w, message, 0, &hit, sizeof(hit), NULL);
		item = found < 0 ? 0 : (int64_t)found + 1;
	}
	remote_close(&r);
	return item;
}

access_object access_at(HWND top, LONG x, LONG y) {
	POINT at = {x, y};
	HWND root = top == GetDesktopWindow() ? NULL : GetAncestor(top, GA_ROOT), w = root ? root : top;
	for (int depth = 0; depth < 32; depth++) {
		HWND child = child_at(w, at);
		if (!child) {
			break;
		}
		w = child;
	}
	/* A window that gives objects of its own: the deepest of them there. */
	access_object own;
	if (access_msaa_at(w, x, y, &own)) {
		return own;
	}
	return (access_object){w, item_at(w, at)};
}

typedef struct {
	uint64_t x_window;
	HWND found;
} shown_in;

static BOOL CALLBACK shows(HWND w, LPARAM asked) {
	shown_in *s = (shown_in *)asked;
	/* Wine keeps the X server's window of a window in this property of it. */
	if ((uint64_t)(uintptr_t)GetPropW(w, L"__wine_x11_whole_window") == s->x_window) {
		s->found = w;
		return FALSE;
	}
	return TRUE;
}

HWND access_window_of_x(uint64_t x_window) {
	shown_in s = {x_window, NULL};
	if (x_window) {
		EnumWindows(shows, (LPARAM)&s);
	}
	/* In a virtual desktop of Wine's only the desktop has a window of the X server's: its windows are inside. */
	HWND desktop = GetDesktopWindow();
	if (!s.found && x_window && (uint64_t)(uintptr_t)GetPropW(desktop, L"__wine_x11_whole_window") == x_window) {
		return desktop;
	}
	return s.found && access_is_program_window(s.found) ? s.found : NULL;
}
