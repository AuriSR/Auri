/*
 * auri-wine-hook: a library the host has Wine load into the process of a
 * program that has the focus (a WH_CALLWNDPROC hook on its thread), to
 * read its menus there: the messages a menu sends its window as it opens,
 * moves and closes (WM_MENUSELECT, WM_EXITMENULOOP) are seen before the
 * window gets them, and the menu's items told to the host (menu.h). Wine
 * selects nothing anew when a menu closes and the user is back in the one
 * it was opened from: WM_UNINITMENUPOPUP tells that.
 *
 * It also copies a document the host asks for, inside the program
 * (hook_document.c), where reading its objects costs no marshalling,
 * answers what only the program can of an element of UI Automation's
 * (hook_uia.c), and tells what the program asks UI Automation to say
 * (hook_note.c) and what its live regions of IAccessible2's say
 * (hook_ia2.c). A keyboard hook on the same thread drops the release of
 * a key the program never saw pressed: one Auri took as its own.
 *
 * It does nothing else, and nothing when the host is not there. What it
 * tells is sent with a short timeout: a host that hangs does not hold the
 * program up.
 */
#include <windows.h>
#include <string.h>

#include "menu.h"

/* How long the host may take to take what is told. */
#define TELL_MS 200

void hook_tell(uint32_t what, const void *told, unsigned size) {
	HWND sink = FindWindowW(AURI_MENU_SINK, NULL);
	if (!sink) {
		return;
	}
	COPYDATASTRUCT data = {what, (DWORD)size, (void *)told};
	DWORD_PTR answer = 0;
	SendMessageTimeoutW(sink, WM_COPYDATA, 0, (LPARAM)&data, SMTO_ABORTIFHUNG | SMTO_BLOCK, TELL_MS, &answer);
}

static void tell_head(uint32_t kind, HWND owner, HMENU menu) {
	menu_told told;
	memset(&told, 0, MENU_TOLD_HEAD);
	told.kind = kind;
	told.owner = (uint64_t)(uintptr_t)owner;
	told.menu = (uint64_t)(uintptr_t)menu;
	hook_tell(AURI_MENU_TOLD, &told, MENU_TOLD_HEAD);
}

static void read_item(HMENU menu, int at, menu_item_told *out) {
	MENUITEMINFOW info;
	memset(&info, 0, sizeof(info));
	memset(out, 0, sizeof(*out));
	info.cbSize = sizeof(info);
	info.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING;
	info.dwTypeData = out->text;
	info.cch = MENU_TEXT - 1;
	if (!GetMenuItemInfoW(menu, (UINT)at, TRUE, &info)) {
		out->text[0] = 0;
		return;
	}
	out->text[MENU_TEXT - 1] = 0;
	out->flags = (info.fType & MFT_SEPARATOR ? MENU_ITEM_SEPARATOR : 0) | (info.fType & MFT_RADIOCHECK ? MENU_ITEM_RADIO : 0) |
		(info.fType & MFT_OWNERDRAW ? MENU_ITEM_DRAWN : 0) | (info.fState & MFS_CHECKED ? MENU_ITEM_CHECKED : 0) |
		(info.fState & (MFS_DISABLED | MFS_GRAYED) ? MENU_ITEM_DISABLED : 0) | (info.fState & MFS_DEFAULT ? MENU_ITEM_DEFAULT : 0) |
		(info.hSubMenu ? MENU_ITEM_SUBMENU : 0);
	out->submenu = (uint64_t)(uintptr_t)info.hSubMenu;
	/* A program draws an item of its own and may still give it a text (MIIM_STRING): that is kept. */
	if (out->flags & MENU_ITEM_SEPARATOR) {
		out->text[0] = 0;
	}
}

/* The position of the item whose command is `id`. */
static int position_of(HMENU menu, UINT id, int count) {
	for (int i = 0; i < count; i++) {
		if (GetMenuItemID(menu, i) == id) {
			return i;
		}
	}
	return -1;
}

static void selected(HWND owner, UINT item, UINT flags, HMENU menu) {
	static menu_told told;
	int count = GetMenuItemCount(menu);
	if (count <= 0) {
		return;
	}
	/* Of an item that opens a menu, WM_MENUSELECT gives its position; of another, its command. */
	int at = flags & MF_POPUP ? (int)item : position_of(menu, item, count);
	if (at < 0 || at >= count || at >= MENU_MOST_ITEMS) {
		return;
	}
	count = count < MENU_MOST_ITEMS ? count : MENU_MOST_ITEMS;
	memset(&told, 0, MENU_TOLD_HEAD);
	told.kind = MENU_SELECTED;
	told.owner = (uint64_t)(uintptr_t)owner;
	told.menu = (uint64_t)(uintptr_t)menu;
	told.selected = (uint32_t)at;
	told.bar = GetMenu(owner) == menu;
	told.system = (flags & MF_SYSMENU) != 0;
	told.count = (uint32_t)count;
	for (int i = 0; i < count; i++) {
		read_item(menu, i, &told.items[i]);
	}
	hook_tell(AURI_MENU_TOLD, &told, (unsigned)(MENU_TOLD_HEAD + sizeof(menu_item_told) * (size_t)count));
}

/* hook_document.c */
UINT hook_document_message(void);
void hook_copy_document(HWND w, WPARAM request, LPARAM host);
/* hook_uia.c */
UINT hook_uia_message(void);
void hook_answer_uia(HWND w, WPARAM request, LPARAM host);
/* hook_note.c */
void hook_take_notes(void);
/* hook_ia2.c */
void hook_hear_live(HWND w);

__declspec(dllexport) LRESULT CALLBACK auri_menu_hook(int code, WPARAM wp, LPARAM lp) {
	static UINT document, uia;
	if (code == HC_ACTION && lp) {
		const CWPSTRUCT *c = (const CWPSTRUCT *)lp;
		hook_take_notes();
		hook_hear_live(c->hwnd);
		if (!document) {
			document = hook_document_message();
			uia = hook_uia_message();
		}
		if (c->message == document && document) {
			hook_copy_document(c->hwnd, c->wParam, c->lParam);
		} else if (c->message == uia && uia) {
			hook_answer_uia(c->hwnd, c->wParam, c->lParam);
		} else if (c->message == WM_MENUSELECT) {
			UINT flags = HIWORD(c->wParam);
			if (flags == 0xFFFF && !c->lParam) {
				tell_head(MENU_ENDED, c->hwnd, NULL);
			} else if (c->lParam && !(flags & MF_SEPARATOR)) {
				selected(c->hwnd, LOWORD(c->wParam), flags, (HMENU)c->lParam);
			}
		} else if (c->message == WM_UNINITMENUPOPUP) {
			tell_head(MENU_CLOSED, c->hwnd, (HMENU)c->wParam);
		} else if (c->message == WM_EXITMENULOOP) {
			tell_head(MENU_ENDED, c->hwnd, NULL);
		}
	}
	return CallNextHookEx(NULL, code, wp, lp);
}

static int is_modifier(WPARAM key) {
	switch (key) {
	case VK_SHIFT: case VK_LSHIFT: case VK_RSHIFT: case VK_CONTROL: case VK_LCONTROL: case VK_RCONTROL:
	case VK_MENU: case VK_LMENU: case VK_RMENU: case VK_LWIN: case VK_RWIN: case VK_CAPITAL: case VK_NUMLOCK:
		return 1;
	}
	return 0;
}

/* A key Auri took as a command of its own (Space, to press what the reading is on) is given back to the program as
 * it comes up: the program has the release and never the press. The Windows screen reader keeps both from it; a
 * control that acts as a key comes up (a check box of the browser's page, on Space) would act on Auri's key again.
 * Such a release is dropped; one of a modifier is not, which may have been held as the hook came. */
__declspec(dllexport) LRESULT CALLBACK auri_key_hook(int code, WPARAM wp, LPARAM lp) {
	static unsigned char down[256];
	if (code == HC_ACTION && wp < 256) {
		if (!(lp & (1u << 31))) {
			down[wp] = 1;
		} else if (down[wp]) {
			down[wp] = 0;
		} else if (!is_modifier(wp)) {
			return 1;
		}
	}
	return CallNextHookEx(NULL, code, wp, lp);
}

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, void *reserved) {
	(void)reserved;
	if (reason == DLL_PROCESS_ATTACH) {
		DisableThreadLibraryCalls(instance);
	}
	return TRUE;
}
