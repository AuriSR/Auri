/* What the hook library tells the host as a program does it (the text of a
 * live region, what the program asks UI Automation to say), told by a
 * thread of the library's own, in the order it was given. The program's
 * thread does not wait for the host, which may be waiting for it: the host
 * asks the program's windows with SMTO_BLOCK, and a program thread sending
 * to the host in that moment waits until one gives up; what it told is
 * then lost.
 */
#include "access_ia2.h"
#include "menu.h"
#include "uia_ask.h"

#include <string.h>

/* What waits to be told (the oldest is let go of past that), and how long the host may take to take it. */
#define WAITING 16
#define TELL_MS 2000
/* The most one tells: the largest of what is told this way. */
#define MOST_TOLD (sizeof(ia2_live_told) > sizeof(uia_note) ? sizeof(ia2_live_told) : sizeof(uia_note))

typedef struct {
	uint32_t what;
	unsigned size;
	BYTE told[MOST_TOLD];
} waiting;

static waiting g_waiting[WAITING];
static int g_first, g_count;
static CRITICAL_SECTION g_lock;
static HANDLE g_wake;
static INIT_ONCE g_started = INIT_ONCE_STATIC_INIT;
static BOOL g_telling;

/* hook.c */
void hook_tell(uint32_t what, const void *told, unsigned size);

static DWORD WINAPI teller(void *unused) {
	static waiting now;
	(void)unused;
	for (;;) {
		WaitForSingleObject(g_wake, INFINITE);
		for (;;) {
			EnterCriticalSection(&g_lock);
			int any = g_count > 0;
			if (any) {
				now = g_waiting[g_first];
				g_first = (g_first + 1) % WAITING, g_count--;
			}
			LeaveCriticalSection(&g_lock);
			if (!any) {
				break;
			}
			HWND sink = FindWindowW(AURI_MENU_SINK, NULL);
			if (sink) {
				COPYDATASTRUCT data = {now.what, (DWORD)now.size, now.told};
				DWORD_PTR answer = 0;
				SendMessageTimeoutW(sink, WM_COPYDATA, 0, (LPARAM)&data, SMTO_ABORTIFHUNG, TELL_MS, &answer);
			}
		}
	}
	return 0;
}

static BOOL CALLBACK start(INIT_ONCE *once, void *unused, void **context) {
	(void)once, (void)unused, (void)context;
	/* Kept loaded while the program runs: the thread runs here. */
	HMODULE self = NULL;
	if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, (LPCWSTR)(void *)teller, &self)) {
		return TRUE;
	}
	InitializeCriticalSection(&g_lock);
	g_wake = CreateEventW(NULL, FALSE, FALSE, NULL);
	HANDLE thread = g_wake ? CreateThread(NULL, 0, teller, NULL, 0, NULL) : NULL;
	if (thread) {
		CloseHandle(thread);
		g_telling = TRUE;
	}
	return TRUE;
}

/* Whether a thread of the library's tells what is given to hook_tell_later. */
int hook_teller(void) {
	InitOnceExecuteOnce(&g_started, start, NULL, NULL);
	return g_telling;
}

/* `told` (at most MOST_TOLD bytes) told to the host by the library's thread; by the caller's when it has none. */
void hook_tell_later(uint32_t what, const void *told, unsigned size) {
	if (!hook_teller() || size > MOST_TOLD) {
		hook_tell(what, told, size);
		return;
	}
	EnterCriticalSection(&g_lock);
	if (g_count == WAITING) {
		g_first = (g_first + 1) % WAITING, g_count--;
	}
	waiting *w = &g_waiting[(g_first + g_count) % WAITING];
	w->what = what, w->size = size;
	memcpy(w->told, told, size);
	g_count++;
	LeaveCriticalSection(&g_lock);
	SetEvent(g_wake);
}
