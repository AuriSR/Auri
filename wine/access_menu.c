/*
 * Programs' menus, for Auri. Wine keeps a menu in the process it belongs
 * to: its items cannot be read from here. So the host has Wine load its
 * hook library (hook.c) into the process of the program in front, on the
 * thread of its window, and the library tells this thread's window what a
 * menu holds as an item of it is selected (menu.h).
 *
 * The menus told are kept while the program is in its menus, and are
 * objects as the controls are: of the window whose menu they are, `item`
 * MENU_TAG with the menu's number (each menu opened has one of its own),
 * its place here and the item's position from 1 (0 is the menu itself). The selected item has the focus; when the menus
 * close, the focus is told again where it is.
 *
 * The library tells this window too what the program asks UI Automation to
 * say (uia_ask.h's uia_note): said when the program is the one in front,
 * as NVDA says nothing of a program in the background; and what the live
 * regions of IAccessible2's of the program say (access_ia2.h).
 *
 * The programs are hooked by access_hooks.c.
 */
#include "access_ia2.h"
#include "menu.h"
#include "uia_ask.h"

#include <stddef.h>
#include <string.h>
#include <wchar.h>

#define MENU_TAG ((int64_t)1 << 62)
/* Menus kept at once: a menu bar and the menus opened from it. */
#define MENUS 8
/* What is told and not dealt with yet. */
#define PENDING 8

typedef struct {
	HWND owner;
	uint64_t menu;
	uint8_t bar;
	uint32_t selected, count;
	menu_item_told items[MENU_MOST_ITEMS];
	/* The order it was told in: the oldest is told over. */
	unsigned told;
	/* Its number, while it is open. */
	uint32_t serial;
} kept_menu;

static kept_menu g_menus[MENUS];
static unsigned g_told;
static uint32_t g_serial;
/* The menu last told, -1 when the program is in none. */
static int g_current = -1;

static menu_told g_pending[PENDING];
static int g_pending_count;
static uia_note g_notes[PENDING];
static int g_note_count;

static HWND g_sink;

static void forget_menus(void);

static LRESULT CALLBACK sink(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	if (message != WM_COPYDATA) {
		return DefWindowProcW(w, message, wp, lp);
	}
	/* Told while the thread may be answering Auri: kept, and dealt with in its loop. */
	const COPYDATASTRUCT *data = (const COPYDATASTRUCT *)lp;
	if (data && data->dwData == AURI_IA2_LIVE) {
		access_ia2_keep_live(data->lpData, data->cbData);
		return TRUE;
	}
	if (data && data->dwData == AURI_UIA_NOTE) {
		if (data->cbData < offsetof(uia_note, text) + sizeof(wchar_t) || data->cbData > sizeof(uia_note) || !data->lpData) {
			return FALSE;
		}
		if (g_note_count == PENDING) {
			memmove(g_notes, g_notes + 1, sizeof(uia_note) * (PENDING - 1));
			g_note_count--;
		}
		uia_note *note = &g_notes[g_note_count++];
		memset(note, 0, sizeof(*note));
		memcpy(note, data->lpData, data->cbData);
		/* Any program may send this: its text ends within it. */
		note->text[UIA_NOTE_TEXT - 1] = 0;
		return TRUE;
	}
	if (!data || data->dwData != AURI_MENU_TOLD || data->cbData < MENU_TOLD_HEAD || data->cbData > sizeof(menu_told) || !data->lpData) {
		return FALSE;
	}
	if (g_pending_count == PENDING) {
		memmove(g_pending, g_pending + 1, sizeof(menu_told) * (PENDING - 1));
		g_pending_count--;
	}
	menu_told *told = &g_pending[g_pending_count++];
	memset(told, 0, sizeof(*told));
	memcpy(told, data->lpData, data->cbData);
	unsigned room = (unsigned)((data->cbData - MENU_TOLD_HEAD) / sizeof(menu_item_told));
	told->count = told->count < room ? told->count : room;
	/* Any program may send this: each item's text ends within it. */
	for (uint32_t i = 0; i < told->count; i++) {
		told->items[i].text[MENU_TEXT - 1] = 0;
	}
	return TRUE;
}

void access_menu_start(void) {
	WNDCLASSW kind = {0};
	kind.lpfnWndProc = sink;
	kind.hInstance = GetModuleHandleW(NULL);
	kind.lpszClassName = AURI_MENU_SINK;
	RegisterClassW(&kind);
	/* Hidden and top-level, as the window NVDA's libraries look for (host.c): Wine does not let
	 * another process find a message-only window of a system process such as this one. */
	g_sink = CreateWindowExW(WS_EX_TOOLWINDOW, AURI_MENU_SINK, L"", WS_POPUP, 0, 0, 0, 0, NULL, NULL, kind.hInstance, NULL);
	access_hooks_start();
}

void access_menu_stop(void) {
	access_hooks_stop();
	/* Nothing is told of the menus while no one listens: what was kept is gone by the next start. */
	forget_menus();
	g_pending_count = 0;
	access_ia2_stop_live();
	if (g_sink) {
		DestroyWindow(g_sink);
		g_sink = NULL;
	}
}

int access_is_menu(access_object o) {
	/* The two top bits: a tree item of a 32-bit program above 2 GB comes sign-extended, with both. */
	return (o.item & ((int64_t)3 << 62)) == MENU_TAG;
}

static access_object object_of(int at, uint32_t item) {
	return (access_object){g_menus[at].owner, MENU_TAG | ((int64_t)g_menus[at].serial << 24) | ((int64_t)at << 16) | item};
}

/* The kept menu and item `o` is: false when it is no longer kept. */
static kept_menu *menu_of(access_object o, uint32_t *item) {
	int at = (int)((o.item >> 16) & 0xFF);
	uint32_t serial = (uint32_t)((o.item >> 24) & 0x3FFFFFFF);
	*item = (uint32_t)(o.item & 0xFFFF);
	if (at >= MENUS || !g_menus[at].owner || g_menus[at].owner != o.window || g_menus[at].serial != serial || *item > g_menus[at].count) {
		return NULL;
	}
	return &g_menus[at];
}

/* The kept menu that `m` is opened from, and its item: -1 when none is kept. */
static int opener_of(const kept_menu *m, uint32_t *item) {
	for (int at = 0; at < MENUS; at++) {
		for (uint32_t i = 0; g_menus[at].owner == m->owner && i < g_menus[at].count; i++) {
			if (g_menus[at].items[i].submenu == m->menu && &g_menus[at] != m) {
				*item = i + 1;
				return at;
			}
		}
	}
	return -1;
}

/* An item's text without its & marks and its accelerator; the accelerator, and of a menu bar's item its access key. */
static void item_text(const kept_menu *m, uint32_t i, wchar_t *name, wchar_t *shortcut) {
	const wchar_t *text = m->items[i].text;
	int n = 0;
	wchar_t key = 0;
	for (const wchar_t *c = text; *c && *c != L'\t' && n < ACCESS_TEXT - 1; c++) {
		if (*c == L'&' && c[1] && c[1] != L'&') {
			key = key ? key : c[1];
			continue;
		}
		c += *c == L'&' && c[1] == L'&';
		name[n++] = *c;
	}
	name[n] = 0;
	const wchar_t *accelerator = wcschr(text, L'\t');
	if (accelerator && accelerator[1]) {
		_snwprintf(shortcut, 32, L"%ls", accelerator + 1);
	} else if (m->bar && key) {
		_snwprintf(shortcut, 32, L"Alt+%lc", (wint_t)towupper(key));
	}
	shortcut[31] = 0;
}

int access_menu_read(access_object o, access_snapshot *out) {
	uint32_t item;
	kept_menu *m = menu_of(o, &item);
	memset(out, 0, sizeof(*out));
	if (!m) {
		return 0;
	}
	wcscpy(out->kind, L"#32768");
	if (!item) {
		uint32_t opened_by;
		int opener = opener_of(m, &opened_by);
		out->role = m->bar ? ROLE_MENU_BAR : ROLE_MENU;
		out->children = (int32_t)m->count;
		if (opener >= 0) {
			wchar_t shortcut[32];
			item_text(&g_menus[opener], opened_by - 1, out->name, shortcut);
		}
		return 1;
	}
	const menu_item_told *it = &m->items[item - 1];
	uint32_t place = 0, among = 0;
	for (uint32_t i = 0; i < m->count; i++) {
		if (!(m->items[i].flags & MENU_ITEM_SEPARATOR)) {
			among++;
			place = i < item ? among : place;
		}
	}
	if (it->flags & MENU_ITEM_SEPARATOR) {
		out->role = ROLE_SEPARATOR;
		return 1;
	}
	out->role = it->flags & MENU_ITEM_RADIO ? ROLE_RADIO_MENU_ITEM : it->flags & MENU_ITEM_CHECKED ? ROLE_CHECK_MENU_ITEM : ROLE_MENU_ITEM;
	out->states = STATE_FOCUSABLE | STATE_SELECTABLE | (it->flags & MENU_ITEM_CHECKED ? STATE_CHECKED | STATE_CHECKABLE : 0) |
		(it->flags & MENU_ITEM_DISABLED ? STATE_UNAVAILABLE : 0) | (it->flags & MENU_ITEM_SUBMENU ? STATE_HAS_POPUP : 0) |
		(g_current >= 0 && m == &g_menus[g_current] && item - 1 == m->selected ? STATE_FOCUSED | STATE_SELECTED : 0);
	out->position = place;
	out->count = among;
	item_text(m, item - 1, out->name, out->shortcut);
	/* The menu it opens, while that is open. */
	for (int at = 0; at < MENUS; at++) {
		out->children += g_menus[at].owner == m->owner && it->submenu && g_menus[at].menu == it->submenu;
	}
	return 1;
}

int access_menu_parent(access_object o, access_object *out) {
	uint32_t item;
	kept_menu *m = menu_of(o, &item);
	if (!m) {
		return 0;
	}
	if (item) {
		*out = object_of((int)(m - g_menus), 0);
		return 1;
	}
	uint32_t opened_by;
	int opener = opener_of(m, &opened_by);
	/* A menu bar, and a menu opened by itself (a context menu), are the window's. */
	*out = opener >= 0 ? object_of(opener, opened_by) : (access_object){m->owner, 0};
	return 1;
}

int access_menu_children(access_object o, access_object *out, int room) {
	uint32_t item;
	kept_menu *m = menu_of(o, &item);
	if (!m) {
		return -1;
	}
	int n = 0;
	if (!item) {
		for (uint32_t i = 1; i <= m->count; i++, n++) {
			if (out && n < room) {
				out[n] = object_of((int)(m - g_menus), i);
			}
		}
		return n;
	}
	for (int at = 0; at < MENUS; at++) {
		if (g_menus[at].owner == m->owner && m->items[item - 1].submenu && g_menus[at].menu == m->items[item - 1].submenu) {
			if (out && n < room) {
				out[n] = object_of(at, 0);
			}
			n++;
		}
	}
	return n;
}

int access_menu_roots(HWND w, access_object *out, int room) {
	int n = 0;
	/* The menu bar first, then a menu opened by itself (a context menu). */
	for (int bar = 1; bar >= 0; bar--) {
		for (int at = 0; at < MENUS; at++) {
			uint32_t item;
			if (g_menus[at].owner == w && g_menus[at].bar == bar && opener_of(&g_menus[at], &item) < 0) {
				if (out && n < room) {
					out[n] = object_of(at, 0);
				}
				n++;
			}
		}
	}
	return n;
}

int access_menu_focus(HWND top, access_object *out) {
	if (g_current < 0 || GetAncestor(g_menus[g_current].owner, GA_ROOTOWNER) != GetAncestor(top, GA_ROOTOWNER)) {
		return 0;
	}
	/* The tell that the menus closed can be lost (the hook waits a short while to send it):
	 * only while the program is still in its menu loop is the kept item its focus. */
	GUITHREADINFO info = {sizeof(info)};
	if (!GetGUIThreadInfo(GetWindowThreadProcessId(g_menus[g_current].owner, NULL), &info) || !(info.flags & GUI_INMENUMODE)) {
		return 0;
	}
	*out = object_of(g_current, g_menus[g_current].selected + 1);
	return 1;
}

static void forget_menus(void) {
	memset(g_menus, 0, sizeof(g_menus));
	g_current = -1;
}

/* Whether `m` was opened, at some depth, from an item of `from`. */
static int opened_from(const kept_menu *m, const kept_menu *from) {
	uint32_t item;
	for (int depth = 0, at = opener_of(m, &item); at >= 0 && depth < MENUS; depth++, at = opener_of(&g_menus[at], &item)) {
		if (&g_menus[at] == from) {
			return 1;
		}
	}
	return 0;
}

static void keep(const menu_told *told) {
	HWND owner = (HWND)(uintptr_t)told->owner;
	if (g_current >= 0 && g_menus[g_current].owner != owner) {
		forget_menus();
	}
	int at = -1, oldest = 0;
	for (int i = 0; i < MENUS; i++) {
		if (g_menus[i].owner == owner && g_menus[i].menu == told->menu) {
			at = i;
		}
		oldest = g_menus[i].told < g_menus[oldest].told ? i : oldest;
	}
	if (at < 0) {
		at = oldest;
		g_menus[at].serial = ++g_serial & 0x3FFFFFFF;
	}
	kept_menu *m = &g_menus[at];
	m->owner = owner;
	m->menu = told->menu;
	m->bar = told->bar;
	m->selected = told->selected;
	m->count = told->count;
	memcpy(m->items, told->items, sizeof(menu_item_told) * told->count);
	m->told = ++g_told;
	g_current = at;
	/* An item of it is selected: the menus opened from it have closed (all found before any is forgotten). */
	int closed[MENUS] = {0};
	for (int i = 0; i < MENUS; i++) {
		closed[i] = i != at && g_menus[i].owner && opened_from(&g_menus[i], m);
	}
	for (int i = 0; i < MENUS; i++) {
		if (closed[i]) {
			memset(&g_menus[i], 0, sizeof(kept_menu));
		}
	}
}

/* A menu closed: the user is at the item it was opened from. */
static void closed(HWND owner, uint64_t menu) {
	for (int at = 0; at < MENUS; at++) {
		if (g_menus[at].owner != owner || g_menus[at].menu != menu) {
			continue;
		}
		uint32_t item;
		int opener = opener_of(&g_menus[at], &item);
		if (opener >= 0) {
			/* Selecting the item again forgets the menus opened from it. */
			g_menus[opener].selected = item - 1;
			g_current = opener;
			int gone[MENUS] = {0};
			for (int i = 0; i < MENUS; i++) {
				gone[i] = g_menus[i].owner && (i == at || opened_from(&g_menus[i], &g_menus[at]));
			}
			for (int i = 0; i < MENUS; i++) {
				if (gone[i]) {
					memset(&g_menus[i], 0, sizeof(kept_menu));
				}
			}
		}
		return;
	}
}

/* How NVDA says what comes with a UI Automation NotificationProcessing: in place of what is being said (2) for
 * ImportantMostRecent (1) and MostRecent (3), before what waits (1) for ImportantAll (0) and
 * ImportantCurrentThenMostRecent (5), else after it (0). */
static int note_order(uint32_t processing) {
	return processing == 1 || processing == 3 ? 2 : processing == 0 || processing == 5 ? 1 : 0;
}

static void deal_with_notes(void) {
	/* As Wine has it now: a program of the desktop's own that took the focus leaves Wine's desktop window in front. */
	HWND front = access_effective_front(GetForegroundWindow());
	DWORD in_front = 0;
	GetWindowThreadProcessId(front, &in_front);
	for (int i = 0; i < g_note_count; i++) {
		HWND w = (HWND)(uintptr_t)g_notes[i].window;
		DWORD pid = 0;
		GetWindowThreadProcessId(w, &pid);
		if (access_is_program_window(w) && pid && pid == in_front) {
			access_tell_note((access_object){w, 0}, g_notes[i].text, note_order(g_notes[i].processing));
		}
	}
	g_note_count = 0;
}

void access_menu_deal(void) {
	int was = g_current, told_any = 0;
	deal_with_notes();
	access_ia2_deal_live();
	for (int i = 0; i < g_pending_count; i++) {
		const menu_told *told = &g_pending[i];
		HWND owner = (HWND)(uintptr_t)told->owner;
		if (!access_is_program_window(owner)) {
			continue;
		}
		told_any = 1;
		if (told->kind == MENU_SELECTED && told->count && told->selected < told->count && !told->system) {
			keep(told);
		} else if (told->kind == MENU_CLOSED && g_current >= 0) {
			closed(owner, told->menu);
		} else if (told->kind == MENU_ENDED) {
			forget_menus();
		}
	}
	g_pending_count = 0;
	/* What it comes to, told once: what was told at once in passing is not said. */
	if (told_any && g_current >= 0) {
		access_tell_focus(object_of(g_current, g_menus[g_current].selected + 1));
	} else if (told_any && was >= 0) {
		/* The focus is where it was before the menus, as the program says it. */
		access_object focus;
		if (access_focus(GetForegroundWindow(), &focus)) {
			access_tell_focus(focus);
		}
	}
}
