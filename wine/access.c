/*
 * The host's reading of programs for Auri: what has the focus, which window
 * is in front, what changed, and the objects Auri asks about, on a
 * connection of its own to Auri.
 *
 * After the greeting the host sends `W` (version 1, then its prefix); then
 * `E` events: [kind u8][process u32][window u64][item i64], kinds 1 focus,
 * 2 a window came to the front (window 0: no window of a program is in front any more), 3 changed, 4 the selection within a list
 * changed, 5 a progress bar moved; of an edit control, 6 the caret moved (to
 * the offset in the item's place), 7 and 8 text put in or taken out ([place
 * u32][length u32] in the item's place), 9 its selection changed; 10 a
 * balloon came on screen (a program's or the tray's notification), 11 a live
 * region's text to say ([text][u8] 1 said before what waits, 2 in place of what is being said); of an object of
 * IAccessible2's, 12 its caret moved ([offset u32] after the event), 13 and
 * 14 text put in or taken out ([place u32][length u32]), 15 its selection
 * changed; 16 a document finished loading; 17 objects came or went inside
 * a window's own objects (only a copy of a document is old); 18 a note of
 * UI Automation's to say, laid out as 11. Auri asks
 * `R`: [id u32][what u8][window u64][item i64], and the host answers `r`:
 * [id u32][status u8] (0 done, 1 gone) and what was asked: 1 the object
 * (laid out by `put_snapshot`, then its parent), 2 its parent, 3 its
 * children ([count u32] and each object), 4 pressed, 5 the focus in the
 * front window, 6 the front window (and its process, u32), 7 the name of its program, 8 an edit
 * control's text ([selection start u32][end u32][text]), 9 the line at the
 * offset in the item's place ([start u32][end u32]), 10 the caret put at
 * that offset, 11 the focus put on the object, 12 the object at the point
 * in the item's place ([x i32][y i32] of the screen) in the window (and its
 * process, u32), 13 the window Wine shows in the X server's window named in
 * the window's place ([process u32], the object, and [u8] 1 when it is a
 * virtual desktop's, whose windows' places are from its corner), 14 where the character at the offset is
 * ([left i32][top i32][width i32][height i32] of the screen), 15 the offset
 * of the character at the point, 16 the text that follows the request (UTF-8)
 * put in at the offset, 17 how the text of a rich edit control is written at
 * the offset ([effects u32][height in twips i32][color u32][background u32]
 * [font text], effects and colors as Windows has them), 18 the X server's
 * window of the virtual desktop of Wine's the host is on ([window u64], 0 on
 * a desktop that is none), from whose corner its windows' places are, 19 a
 * copy of the document (access_document.c, doc.h), from the record whose
 * number follows the request ([u32]): [total u32][first u32][count u32]
 * [cut u8] and the records that fit. Offsets count characters, as Auri does (a UTF-16 pair is
 * one). Numbers least significant byte first, text [length u32] and UTF-8.
 *
 * Windows tells what happened through out-of-context event hooks, delivered
 * to this thread while it waits for messages, and also while it waits for a
 * program to answer one of its own: they are only queued there, and dealt
 * with once the thread is back in its loop.
 */
#include "link.h"
#include "access_ia2.h"
#include "access_out.h"
#include "access_uia.h"
#include <commctrl.h>
#include <stdlib.h>
#include <string.h>

#define WM_ACCESS_REQUEST (WM_APP + 1)
#define WM_ACCESS_LOST (WM_APP + 2)
/* Events kept while the thread is busy; more than that are dropped. */
#define QUEUE 1024
#define RETRY_MS 1000
#define CONNECT_MS 2000
/* How often what has the focus is looked at again (access_poll.c). */
#define POLL_MS 100

typedef struct {
	DWORD event;
	HWND window;
	LONG object, child;
} happened;

/* Used by the access thread only (the hooks are called on it). */
static happened g_queue[QUEUE];
static int g_queued;
static SOCKET g_socket = INVALID_SOCKET;
static HANDLE g_reader;
static access_object g_last_focus;

static HANDLE g_thread, g_stop;
static DWORD g_thread_id;

static void send_out(char kind) {
	out_send(g_socket, kind);
}

void access_send(char kind) {
	send_out(kind);
}

void access_tell(int kind, access_object o) {
	DWORD pid = 0;
	GetWindowThreadProcessId(o.window, &pid);
	begin();
	put8((uint8_t)kind);
	put32(pid);
	put_object(o);
	send_out('E');
}

static void tell_said(int kind, access_object o, const wchar_t *text, int order) {
	DWORD pid = 0;
	GetWindowThreadProcessId(o.window, &pid);
	begin();
	put8((uint8_t)kind);
	put32(pid);
	put_object(o);
	put_text(text);
	put8((uint8_t)order);
	send_out('E');
}

void access_tell_live(access_object o, const wchar_t *text, int assertive) {
	tell_said(ACCESS_TOLD_LIVE, o, text, assertive != 0);
}

void access_tell_note(access_object o, const wchar_t *text, int order) {
	tell_said(ACCESS_TOLD_NOTE, o, text, order);
}

void access_tell_at(int kind, access_object o, uint32_t first, uint32_t second, int both) {
	DWORD pid = 0;
	GetWindowThreadProcessId(o.window, &pid);
	begin();
	put8((uint8_t)kind);
	put32(pid);
	put_object(o);
	put32(first);
	if (both) {
		put32(second);
	}
	send_out('E');
}

void access_tell_focus(access_object o) {
	if (o.window == g_last_focus.window && o.item == g_last_focus.item) {
		return;
	}
	g_last_focus = o;
	access_tell(ACCESS_TOLD_FOCUS, o);
	/* What it is now, against which what changes is told. */
	access_forget();
	access_look_again(o);
}

/* A window came to the front: told, and the focus in it when it is not the window Wine said came. */
static void came_to_front(HWND front, int with_focus) {
	g_last_focus = (access_object){0};
	access_front_told(front);
	access_menu_watch(front);
	access_tell(ACCESS_TOLD_FOREGROUND, (access_object){front, 0});
	access_object focus;
	if (with_focus && access_focus(front, &focus)) {
		access_tell_focus(focus);
	}
}

/* The window told in front went, and Wine told nothing of what came after it. */
static void look_at_front(void) {
	HWND now = NULL;
	if (!access_front_gone(&now)) {
		return;
	}
	if (now) {
		came_to_front(now, 1);
	} else {
		g_last_focus = (access_object){0};
		access_tell(ACCESS_TOLD_FOREGROUND, (access_object){0});
	}
}

static void deal_with(const happened *h) {
	HWND w = h->window;
	if (!access_is_program_window(w)) {
		return;
	}
	/* The browser's own objects inside a page of MSHTML's, of another tree than the page's copy: what changes in
	 * the element that has the focus is looked at by the poll (access_poll.c), and the focus told as the copy's. */
	if (h->event != EVENT_OBJECT_FOCUS && h->event != EVENT_SYSTEM_FOREGROUND && access_page_of(w) && !access_is_page(w)) {
		return;
	}
	switch (h->event) {
	case EVENT_SYSTEM_FOREGROUND:
	case EVENT_SYSTEM_DIALOGSTART: {
		/* A modal dialog's owner told in front: the dialog is. */
		HWND front = access_effective_front(w);
		if (front && (h->event == EVENT_SYSTEM_FOREGROUND || front != access_front())) {
			came_to_front(front, front != w || h->event == EVENT_SYSTEM_DIALOGSTART);
		}
		break;
	}
	case EVENT_OBJECT_LIVEREGIONCHANGED: {
		/* A live region changed: its name said, as NVDA says it. */
		access_object live = {w, 0};
		access_snapshot *s = malloc(sizeof(*s));
		if (h->child != CHILDID_SELF && !access_msaa_from_event(w, h->object, h->child, &live)) {
			live = h->child > 0 && access_is_list(w) ? (access_object){w, h->child} : (access_object){w, 0};
		}
		/* Of IAccessible2's, what was put in it is said (access_ia2_events.c). */
		if (s && !access_ia2_live_by_text(live) && access_read(live, s) && s->name[0]) {
			access_tell_live(live, s->name, 0);
		}
		free(s);
		break;
	}
	case EVENT_SYSTEM_ALERT: {
		/* An alert a program's own object says came: said as NVDA says one, of the alert role only. */
		access_object alert;
		access_snapshot *s = malloc(sizeof(*s));
		if (s && access_msaa_from_event(w, h->object, h->child, &alert) && access_read(alert, s) && s->role == ROLE_ALERT) {
			access_tell(ACCESS_TOLD_APPEARED, alert);
		}
		free(s);
		break;
	}
	case EVENT_OBJECT_SHOW:
		/* A balloon shown, as NVDA's help balloons are said; a tool tip is not (NVDA's Report tooltips is off). */
		if (access_class_is(w, TOOLTIPS_CLASSW) && (GetWindowLongW(w, GWL_STYLE) & TTS_BALLOON) && IsWindowVisible(w)) {
			access_tell(ACCESS_TOLD_APPEARED, (access_object){w, 0});
		}
		break;
	case EVENT_OBJECT_LOCATIONCHANGE:
		/* The caret, of a Wine that tells where it is: the edit control that has the focus looked at at once. */
		if (h->object == OBJID_CARET && w == g_last_focus.window) {
			access_look_again(g_last_focus);
		}
		break;
	case EVENT_OBJECT_FOCUS:
		/* Focus in a window not in front (one being made) is not the user's, as NVDA leaves it. */
		if (GetAncestor(w, GA_ROOTOWNER) != GetAncestor(GetForegroundWindow(), GA_ROOTOWNER)) {
			break;
		}
		access_object focus;
		if ((h->object == OBJID_CLIENT || h->object == OBJID_WINDOW) && access_focus_to_tell(w, h->object, h->child, &focus)) {
			access_tell_focus(focus);
		}
		break;
	case EVENT_OBJECT_SELECTION:
	case EVENT_OBJECT_SELECTIONADD:
	case EVENT_OBJECT_SELECTIONREMOVE:
	case EVENT_OBJECT_SELECTIONWITHIN:
	case EVENT_OBJECT_STATECHANGE:
	case EVENT_OBJECT_NAMECHANGE:
	case EVENT_OBJECT_VALUECHANGE:
	case EVENT_OBJECT_DESCRIPTIONCHANGE: {
		/* A list, tree or tab list that has the focus: the item in focus may be another now. */
		if (access_thread_focus(w) == w) {
			access_object now = access_focus_of(w);
			if (now.item && (now.item != g_last_focus.item || now.window != g_last_focus.window)) {
				access_tell_focus(now);
				break;
			}
		}
		access_object own;
		int of_own = h->child != CHILDID_SELF && access_msaa_from_event(w, h->object, h->child, &own);
		if (h->event == EVENT_OBJECT_SELECTION || h->event == EVENT_OBJECT_SELECTIONADD || h->event == EVENT_OBJECT_SELECTIONREMOVE ||
			h->event == EVENT_OBJECT_SELECTIONWITHIN) {
			access_tell(ACCESS_TOLD_SELECTION, (access_object){w, 0});
		} else if (h->event == EVENT_OBJECT_VALUECHANGE && access_is_progress_bar(w)) {
			access_tell(ACCESS_TOLD_PROGRESS, (access_object){w, 0});
		} else {
			access_tell(ACCESS_TOLD_CHANGED, of_own ? own : h->child > 0 && access_is_list(w) ? (access_object){w, h->child} : (access_object){w, 0});
		}
		break;
	}
	case EVENT_OBJECT_REORDER:
		if (access_has_msaa(w)) {
			access_tell(ACCESS_TOLD_REORDERED, (access_object){w, 0});
		}
		break;
	case IA2_EVENT_TEXT_CARET_MOVED:
	case IA2_EVENT_TEXT_INSERTED:
	case IA2_EVENT_TEXT_REMOVED:
	case IA2_EVENT_TEXT_SELECTION_CHANGED:
	case IA2_EVENT_DOCUMENT_LOAD_COMPLETE:
		access_ia2_event(w, h->event, h->object, h->child);
		break;
	}
}

/* What IAccessible2 tells that is dealt with. */
static int of_ia2(DWORD event) {
	return event == IA2_EVENT_TEXT_CARET_MOVED || event == IA2_EVENT_TEXT_INSERTED || event == IA2_EVENT_TEXT_REMOVED ||
		event == IA2_EVENT_TEXT_SELECTION_CHANGED || event == IA2_EVENT_DOCUMENT_LOAD_COMPLETE;
}

static void CALLBACK heard(HWINEVENTHOOK hook, DWORD event, HWND w, LONG object, LONG child, DWORD thread, DWORD time) {
	(void)hook, (void)thread, (void)time;
	if (!w || g_socket == INVALID_SOCKET) {
		return;
	}
	if (event == EVENT_OBJECT_LOCATIONCHANGE ? object != OBJID_CARET : (object != OBJID_CLIENT && object != OBJID_WINDOW)) {
		return;
	}
	/* Of the windows shown, only balloons are looked at. */
	if (event == EVENT_OBJECT_SHOW && (object != OBJID_WINDOW || !access_class_is(w, TOOLTIPS_CLASSW))) {
		return;
	}
	if (event != EVENT_SYSTEM_FOREGROUND && event != EVENT_SYSTEM_DIALOGSTART && event != EVENT_OBJECT_FOCUS && event != EVENT_OBJECT_SHOW && event != EVENT_SYSTEM_ALERT &&
		event != EVENT_OBJECT_LIVEREGIONCHANGED && event != EVENT_OBJECT_REORDER && !of_ia2(event) &&
		(event < EVENT_OBJECT_SELECTION || event > EVENT_OBJECT_VALUECHANGE)) {
		return;
	}
	if (g_queued == QUEUE) {
		memmove(g_queue, g_queue + 1, sizeof(happened) * (QUEUE - 1));
		g_queued--;
	}
	g_queue[g_queued++] = (happened){event, w, object, child};
}

static void deal_with_queued(void) {
	access_menu_deal();
	/* What is dealt with may queue more (see above): taken out one at a time. */
	for (int rounds = 0; g_queued > 0 && rounds < QUEUE; rounds++) {
		happened h = g_queue[0];
		memmove(g_queue, g_queue + 1, sizeof(happened) * (size_t)(g_queued - 1));
		g_queued--;
		/* The same thing told again at once is told once. */
		const happened *next = &g_queue[0];
		if (g_queued > 0 && h.event == next->event && h.window == next->window && h.object == next->object && h.child == next->child) {
			continue;
		}
		deal_with(&h);
	}
}

/* Auri's requests, read on a thread of their own and handed to the access thread. */
static DWORD WINAPI read_requests(void *socket) {
	SOCKET s = (SOCKET)(uintptr_t)socket;
	static char request[ACCESS_MOST_REQUEST];
	for (;;) {
		char kind = 0;
		unsigned length = 0;
		if (!link_read(s, &kind, request, sizeof(request), &length)) {
			break;
		}
		char *copy = kind == 'R' ? malloc(length ? length : 1) : NULL;
		if (copy) {
			memcpy(copy, request, length);
			if (!PostThreadMessageW(g_thread_id, WM_ACCESS_REQUEST, length, (LPARAM)copy)) {
				free(copy);
			}
		}
	}
	PostThreadMessageW(g_thread_id, WM_ACCESS_LOST, 0, 0);
	return 0;
}

static void lose(void) {
	if (g_socket == INVALID_SOCKET) {
		return;
	}
	shutdown(g_socket, SD_BOTH);
	if (g_reader) {
		WaitForSingleObject(g_reader, 2000);
		CloseHandle(g_reader);
		g_reader = NULL;
	}
	closesocket(g_socket);
	g_socket = INVALID_SOCKET;
	g_queued = 0;
	access_front_told(NULL);
	access_forget();
}

static void connect_to_auri(void) {
	SOCKET s = link_open(CONNECT_MS);
	if (s == INVALID_SOCKET) {
		return;
	}
	/* The version of what is said here, and the prefix: Auri reads the windows of its processes through this host. */
	char hello[1 + 3 * 1024] = {1};
	unsigned length = 1 + link_prefix(hello + 1, sizeof(hello) - 1);
	DWORD forever = 0;
	if (!link_write(s, 'W', hello, length)) {
		closesocket(s);
		return;
	}
	setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, (const char *)&forever, sizeof(forever));
	g_socket = s;
	g_reader = CreateThread(NULL, 0, read_requests, (void *)(uintptr_t)s, 0, NULL);
	if (!g_reader) {
		lose();
		return;
	}
	/* What is in front now, when Wine has a window of a program there. */
	g_last_focus = (access_object){0};
	HWND front = access_effective_front(GetForegroundWindow());
	if (access_is_program_window(front)) {
		came_to_front(front, 1);
	}
}

static DWORD WINAPI access_thread(void *unused) {
	(void)unused;
	/* A program's own objects are asked through COM (access_msaa.c). */
	CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
	DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
	HWINEVENTHOOK front = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK dialogs = SetWinEventHook(EVENT_SYSTEM_DIALOGSTART, EVENT_SYSTEM_DIALOGSTART, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK objects = SetWinEventHook(EVENT_OBJECT_FOCUS, EVENT_OBJECT_VALUECHANGE, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK shown = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK alerts = SetWinEventHook(EVENT_SYSTEM_ALERT, EVENT_SYSTEM_ALERT, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK live = SetWinEventHook(EVENT_OBJECT_LIVEREGIONCHANGED, EVENT_OBJECT_LIVEREGIONCHANGED, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK reordered = SetWinEventHook(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, NULL, heard, 0, 0, flags);
	HWINEVENTHOOK ia2 = SetWinEventHook(IA2_EVENT_ACTION_CHANGED, IA2_EVENT_VISIBLE_DATA_CHANGED, NULL, heard, 0, 0, flags);
	access_menu_start();
	DWORD next_try = 0, next_look = 0;
	while (WaitForSingleObject(g_stop, 0) != WAIT_OBJECT_0) {
		if (g_socket == INVALID_SOCKET && (LONG)(GetTickCount() - next_try) >= 0) {
			connect_to_auri();
			next_try = GetTickCount() + RETRY_MS;
		}
		/* Linked, what has the focus is looked at again every POLL_MS (access_poll.c). */
		DWORD now = GetTickCount();
		if (g_socket != INVALID_SOCKET && (LONG)(now - next_look) >= 0) {
			look_at_front();
			access_look_again(g_last_focus);
			access_look_at_bars();
			next_look = now + POLL_MS;
		}
		MsgWaitForMultipleObjects(1, &g_stop, FALSE, g_socket == INVALID_SOCKET ? RETRY_MS : POLL_MS, QS_ALLINPUT);
		MSG m;
		while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) {
			if (m.message == WM_ACCESS_REQUEST) {
				access_answer((const char *)m.lParam, (unsigned)m.wParam);
				free((void *)m.lParam);
			} else if (m.message == WM_ACCESS_LOST) {
				lose();
			} else {
				DispatchMessageW(&m);
			}
			deal_with_queued();
		}
		deal_with_queued();
		access_uia_deal_with_heard();
	}
	UnhookWinEvent(front);
	UnhookWinEvent(dialogs);
	UnhookWinEvent(objects);
	UnhookWinEvent(shown);
	UnhookWinEvent(alerts);
	UnhookWinEvent(live);
	UnhookWinEvent(ia2);
	UnhookWinEvent(reordered);
	access_msaa_stop();
	access_uia_stop();
	CoUninitialize();
	access_menu_stop();
	lose();
	return 0;
}

void access_start(void) {
	if (g_thread && WaitForSingleObject(g_stop, 0) == WAIT_OBJECT_0) {
		/* The last one was told to stop and was slow to (a hung program's timeouts add up, and a call into a
		 * hung program has none): it ends before another starts, as the two would share everything. Not waited
		 * for here, which would keep the host from all else: started on a later check, once it has ended. */
		if (WaitForSingleObject(g_thread, 0) != WAIT_OBJECT_0) {
			return;
		}
		CloseHandle(g_thread);
		CloseHandle(g_stop);
		g_thread = g_stop = NULL;
	}
	if (g_thread) {
		return;
	}
	g_stop = CreateEventW(NULL, TRUE, FALSE, NULL);
	g_thread = g_stop ? CreateThread(NULL, 0, access_thread, NULL, 0, &g_thread_id) : NULL;
	if (!g_thread && g_stop) {
		CloseHandle(g_stop);
		g_stop = NULL;
	}
}

void access_stop(void) {
	if (!g_thread) {
		return;
	}
	SetEvent(g_stop);
	if (WaitForSingleObject(g_thread, 5000) != WAIT_OBJECT_0) {
		/* Still busy: its handles stay, the event for it to see that it is to stop, until it has. */
		return;
	}
	CloseHandle(g_thread);
	CloseHandle(g_stop);
	g_thread = g_stop = NULL;
}
