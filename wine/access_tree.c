/*
 * Where a program's objects are among each other: a control's parent and
 * children, as Windows' own controls have them, with a group box the
 * container of the controls inside it, as NVDA has it; the items of lists,
 * trees and tab lists; a program's open menus (access_menu.c).
 */
#include "access.h"

#include <commctrl.h>

static int is_group_box(HWND w) {
	return access_class_is(w, L"Button") && (GetWindowLongW(w, GWL_STYLE) & BS_TYPEMASK) == BS_GROUPBOX;
}

static int inside(const RECT *in, const RECT *around) {
	return in->left >= around->left && in->right <= around->right && in->top >= around->top && in->bottom <= around->bottom;
}

/* Group boxes looked at, at most, among a window's controls. */
#define MOST_BOXES 64

/* Of the group boxes before control `w` (its siblings, in their order), the last that is around it. */
static HWND in_box(HWND w, const HWND *boxes, const RECT *around, int count) {
	RECT at;
	GetWindowRect(w, &at);
	for (int i = count - 1; i >= 0; i--) {
		if (inside(&at, &around[i])) {
			return boxes[i];
		}
	}
	return NULL;
}

/* The group box a control is in: a visible one before it, around it. Windows makes it no parent of the
 * control; NVDA has it be the control's container (findGroupboxObject), said as the focus comes into it. */
static HWND group_box_around(HWND w) {
	RECT at, box;
	GetWindowRect(w, &at);
	for (HWND before = GetWindow(w, GW_HWNDPREV); before; before = GetWindow(before, GW_HWNDPREV)) {
		if (IsWindowVisible(before) && is_group_box(before) && GetWindowRect(before, &box) && inside(&at, &box)) {
			return before;
		}
	}
	return NULL;
}

HWND access_parent_window(HWND w) {
	HWND up = GetAncestor(w, GA_PARENT);
	if (up && up != GetDesktopWindow()) {
		return up;
	}
	/* A combo box's drop-down list is a window of its own, owned by the combo box. */
	HWND owner = GetWindow(w, GW_OWNER);
	return access_class_is(w, L"ComboLBox") && owner && access_class_is(owner, L"ComboBox") ? owner : NULL;
}

int access_parent(access_object o, access_object *out) {
	if (!IsWindow(o.window)) {
		return 0;
	}
	if (access_is_menu(o)) {
		return access_menu_parent(o, out);
	}
	if (access_is_msaa(o)) {
		return access_msaa_parent(o, out);
	}
	if (o.item && access_class_is(o.window, WC_TREEVIEWW)) {
		*out = (access_object){o.window, access_tree_next(o.window, TVGN_PARENT, o.item)};
		return 1;
	}
	if (o.item) {
		*out = (access_object){o.window, 0};
		return 1;
	}
	HWND box = group_box_around(o.window);
	HWND up = box ? box : access_parent_window(o.window);
	*out = (access_object){up, 0};
	return up != NULL;
}

/* Up to this many items of a list are told: one that has more is a long one, read item by item. */
#define MOST_ITEMS 4096

int access_children(access_object o, access_object *out, int room) {
	HWND w = o.window;
	if (!IsWindow(w)) {
		return -1;
	}
	if (access_is_menu(o)) {
		return access_menu_children(o, out, room);
	}
	if (access_is_msaa(o) || (!o.item && access_has_msaa(w))) {
		return access_msaa_children(o, out, room);
	}
	int n = 0;
#define ADD(item_window, item)                                                                                                                       \
	do {                                                                                                                                             \
		if (out && n < room) {                                                                                                                       \
			out[n] = (access_object){(item_window), (item)};                                                                                         \
		}                                                                                                                                            \
		n++;                                                                                                                                         \
	} while (0)
	LRESULT count = -1;
	if (!o.item && access_is_list(w)) {
		count = access_ask(w, LB_GETCOUNT, 0, 0);
	} else if (!o.item && access_class_is(w, WC_LISTVIEWW)) {
		count = access_ask(w, LVM_GETITEMCOUNT, 0, 0);
	} else if (!o.item && access_class_is(w, WC_TABCONTROLW)) {
		count = access_ask(w, TCM_GETITEMCOUNT, 0, 0);
	} else if (!o.item && access_class_is(w, STATUSCLASSNAMEW)) {
		/* A status bar's parts. */
		count = access_status_parts(w);
	} else if (access_class_is(w, WC_TREEVIEWW)) {
		int64_t first = o.item ? access_tree_next(w, TVGN_CHILD, o.item) : access_tree_next(w, TVGN_ROOT, 0);
		/* The items under a collapsed one are not on the screen. */
		if (o.item && !tree_expanded(w, o.item)) {
			return 0;
		}
		for (int64_t item = first; item && n < MOST_ITEMS; item = access_tree_next(w, TVGN_NEXT, item)) {
			ADD(w, item);
		}
		return n;
	} else if (o.item) {
		return 0;
	}
	if (count >= 0) {
		for (LRESULT i = 1; i <= count && i <= MOST_ITEMS; i++) {
			ADD(w, i);
		}
		/* A tab control's page, when the windows that show it are its own (the help viewer's contents tree). */
		for (HWND child = access_class_is(w, WC_TABCONTROLW) ? GetWindow(w, GW_CHILD) : NULL; child && n < MOST_ITEMS; child = GetWindow(child, GW_HWNDNEXT)) {
			if (IsWindowVisible(child)) {
				ADD(child, 0);
			}
		}
		return n;
	}
	/* A group box's controls are its own; a window's are those in no group box. */
	HWND box = is_group_box(w) ? w : NULL;
	HWND boxes[MOST_BOXES];
	RECT around[MOST_BOXES];
	int boxed = 0;
	/* A group box that is a parent too (rare): its own windows first. */
	for (HWND child = box ? GetWindow(box, GW_CHILD) : NULL; child && n < MOST_ITEMS; child = GetWindow(child, GW_HWNDNEXT)) {
		if (IsWindowVisible(child)) {
			ADD(child, 0);
		}
	}
	for (HWND child = GetWindow(box ? GetAncestor(w, GA_PARENT) : w, GW_CHILD); child && n < MOST_ITEMS; child = GetWindow(child, GW_HWNDNEXT)) {
		if (!IsWindowVisible(child)) {
			continue;
		}
		if (box ? in_box(child, boxes, around, boxed) == box : !in_box(child, boxes, around, boxed)) {
			ADD(child, 0);
		}
		if (is_group_box(child) && boxed < MOST_BOXES) {
			boxes[boxed] = child;
			GetWindowRect(child, &around[boxed++]);
		}
	}
	if (box) {
		return n;
	}
	/* Its menus, while they are open (access_menu.c). */
	return n + access_menu_roots(w, out && n < room ? out + n : NULL, n < room ? room - n : 0);
#undef ADD
}
