/*
 * Which window is in front and where the focus is, as Windows has them
 * where Wine says otherwise.
 *
 * - A window a modal dialog disabled is not in front: the dialog is (its
 *   last active popup, or an enabled window it owns, a dialog first).
 * - Focus told on a window the user cannot see, on a dialog going away, or
 *   on a window other than the one its thread has the focus in, is not the
 *   user's.
 * - A program built with MFC tells the focus on a window of its own class
 *   while the focus is in a control inside it: the control is told.
 * - The window told in front can go without Wine telling what came to the
 *   front after it (a window manager such as Marco leaves the X server
 *   naming the window that closed): it is looked at again, and what is in
 *   front then is told, or that no window of a program is.
 */
#include "access.h"
#include "access_uia.h"

/* The window last told in front: NULL when none is. */
static HWND g_front;

static int can_be_in_front(HWND w) {
	if (!w || !IsWindow(w) || !IsWindowVisible(w) || w == GetDesktopWindow()) {
		return 0;
	}
	/* Not a menu, not the desktop, not a window that is never activated. */
	if (access_class_is(w, L"#32768") || access_class_is(w, L"#32769")) {
		return 0;
	}
	return !(GetWindowLongW(w, GWL_EXSTYLE) & WS_EX_NOACTIVATE);
}

static int owned_by(HWND w, HWND owner) {
	HWND at = w;
	for (int i = 0; i < 8 && at; i++) {
		HWND up = GetWindow(at, GW_OWNER);
		if (!up || up == at) {
			return 0;
		}
		if (up == owner) {
			return 1;
		}
		at = up;
	}
	return 0;
}

/* The enabled windows an owner has: the one in front, a dialog, another. */
typedef struct {
	HWND owner, front, dialog, other;
	int seen;
} popups;

static BOOL CALLBACK popup_found(HWND w, LPARAM found) {
	popups *f = (popups *)found;
	if (++f->seen > 512) {
		return FALSE;
	}
	if (w == f->owner || (GetWindowLongW(w, GWL_STYLE) & WS_CHILD) || IsIconic(w) || !IsWindowEnabled(w) || !can_be_in_front(w) ||
		!access_is_program_window(w) || !owned_by(w, f->owner)) {
		return TRUE;
	}
	if (w == GetForegroundWindow()) {
		f->front = w;
		return FALSE;
	}
	if (access_class_is(w, L"#32770")) {
		f->dialog = f->dialog ? f->dialog : w;
	} else {
		f->other = f->other ? f->other : w;
	}
	return TRUE;
}

HWND access_effective_front(HWND w) {
	if (!w || !IsWindow(w)) {
		return NULL;
	}
	HWND root = GetAncestor(w, GA_ROOT);
	w = root ? root : w;
	for (int depth = 0; depth < 8; depth++) {
		HWND popup = GetLastActivePopup(w);
		if (popup && popup != w && can_be_in_front(popup) && IsWindowEnabled(popup)) {
			if (!IsWindowEnabled(w) || GetForegroundWindow() == popup) {
				w = popup;
				continue;
			}
			break;
		}
		if (!IsWindowEnabled(w)) {
			popups f = {w, NULL, NULL, NULL, 0};
			EnumWindows(popup_found, (LPARAM)&f);
			HWND found = f.front ? f.front : f.dialog ? f.dialog : f.other;
			if (found && found != w) {
				w = found;
				continue;
			}
		}
		break;
	}
	return w;
}

int access_focus_to_tell(HWND w, LONG object, LONG child, access_object *out) {
	GUITHREADINFO info = {sizeof(info)};
	DWORD thread = GetWindowThreadProcessId(w, NULL);
	int asked = thread && GetGUIThreadInfo(thread, &info);
	HWND focus = asked && info.hwndFocus && IsWindow(info.hwndFocus) ? info.hwndFocus : NULL;
	int in_menus = asked && (info.flags & (GUI_INMENUMODE | GUI_SYSTEMMENUMODE | GUI_POPUPMENUMODE));
	int combo_list = access_class_is(w, L"ComboLBox");
	/* Not shown: a drop-down list closing, a window being made. */
	if (!IsWindowVisible(w) && (combo_list || focus != w)) {
		return 0;
	}
	/* A dialog going away: EndDialog leaves it without its title for a moment. */
	if (access_class_is(w, L"#32770") && access_ask(w, WM_GETTEXTLENGTH, 0, 0) == 0) {
		return 0;
	}
	/* Its thread has the focus elsewhere. */
	if (!in_menus && !combo_list && focus && focus != w && !IsChild(focus, w) && !IsChild(w, focus)) {
		return 0;
	}
	if (object == OBJID_CLIENT && child == 0 && !access_known_control(w) && focus && focus != w && IsChild(w, focus)) {
		w = focus;
	}
	/* In a window a modal dialog disabled: where the focus is in the dialog. */
	HWND root = GetAncestor(w, GA_ROOT);
	if (!IsWindowEnabled(w) || (root && !IsWindowEnabled(root))) {
		HWND front = access_effective_front(w);
		if (front && front != root && IsWindowEnabled(front)) {
			HWND inside = access_thread_focus(front);
			w = inside && IsWindowEnabled(inside) && GetAncestor(inside, GA_ROOT) == front ? inside : front;
			child = 0;
		}
	}
	/* A window whose objects are UI Automation's: where the focus is in it (it tells of that itself, after). */
	if (object == OBJID_CLIENT && child == CHILDID_SELF && access_msaa_is_uia(w)) {
		*out = access_focus_of(w);
		return 1;
	}
	/* A page of MSHTML's, or a window of the browser's in it (whose own objects are of another tree than the
	 * page's copy): the page's element that has the focus. */
	HWND page = access_page_of(w);
	if (page) {
		*out = access_focus_of(page);
		return 1;
	}
	if (access_msaa_from_event(w, object, child, out)) {
		return 1;
	}
	*out = child > 0 && access_is_list(w) ? (access_object){w, child} : access_focus_of(w);
	return 1;
}

void access_front_told(HWND w) {
	g_front = w;
}

HWND access_front(void) {
	return g_front;
}

int access_front_gone(HWND *now) {
	if (!g_front || (IsWindow(g_front) && IsWindowVisible(g_front))) {
		return 0;
	}
	HWND front = access_effective_front(GetForegroundWindow());
	*now = front && front != g_front && access_is_program_window(front) ? front : NULL;
	g_front = NULL;
	return 1;
}
