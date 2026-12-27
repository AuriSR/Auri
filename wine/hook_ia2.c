/* The text a program puts into a live region of IAccessible2's, read in
 * the program as the program tells of it (an in-context WinEvent hook of
 * the program's own, as NVDA reads it), and told to the host
 * (access_ia2.h). A browser keeps only the last text it put in: once the
 * event reached the host, that is all the host could ask for, and of two
 * messages a chat puts in at once the first would never be said.
 *
 * What is read is told by a thread of the library's own (hook_teller.c):
 * the program's thread does not wait for the host, which may be waiting for
 * it (a message it sent the program) as the program tells of the change.
 *
 * Set up once the library is in the program, and kept only when Wine calls
 * the hook in the program as it is told: a probe of the library's own is
 * told first. The host reads the regions itself otherwise, and while it
 * has not heard from the library that it tells them, which the library
 * says again to a host that came after another.
 */
#include "access_ia2.h"
#include "menu.h"

#include <stddef.h>
#include <string.h>
#include <wchar.h>

/* An object id no program tells of: the probe. */
#define PROBE_OBJECT 0x41754C76
/* How often the host's window is looked for, to tell a host that came after another. */
#define LOOK_EVERY_MS 1000

static volatile LONG g_probed, g_hearing;

/* hook_teller.c */
int hook_teller(void);
void hook_tell_later(uint32_t what, const void *told, unsigned size);

static void tell(const ia2_live_told *told) {
	hook_tell_later(AURI_IA2_LIVE, told, (unsigned)(offsetof(ia2_live_told, said) + (wcslen(told->said) + 1) * sizeof(wchar_t)));
}

/* That the program's live regions are told from here, to the host there is now (by any of its hooked threads). */
static void tell_hearing(HWND w) {
	ia2_live_told told;
	told.window = (uint64_t)(uintptr_t)w;
	told.how = IA2_LIVE_NONE;
	told.said[0] = 0;
	tell(&told);
}

static void CALLBACK heard(HWINEVENTHOOK hook, DWORD event, HWND w, LONG object, LONG child, DWORD thread, DWORD time) {
	(void)hook, (void)event, (void)thread, (void)time;
	if (object == PROBE_OBJECT) {
		g_probed = 1;
		return;
	}
	if (!w || !FindWindowW(AURI_MENU_SINK, NULL)) {
		return;
	}
	HRESULT com = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
	IAccessible *acc = NULL;
	IAccessible2 *a2 = NULL;
	VARIANT which;
	VariantInit(&which);
	if (SUCCEEDED(AccessibleObjectFromEvent(w, (DWORD)object, (DWORD)child, &acc, &which)) && acc) {
		a2 = V_VT(&which) == VT_I4 && V_I4(&which) == CHILDID_SELF ? ia2_of(acc) : NULL;
		IAccessible_Release(acc);
	}
	VariantClear(&which);
	IAccessibleText *t = a2 ? ia2_text_of(a2) : NULL;
	IA2TextSegment put = {0};
	if (t && IAccessibleText_get_newText(t, &put) == S_OK && put.text && put.start >= 0) {
		ia2_live_told told;
		told.how = (uint32_t)ia2_live_said(a2, t, &put, told.said, ACCESS_TEXT);
		if (told.how != IA2_LIVE_NONE) {
			told.window = (uint64_t)(uintptr_t)w, told.object = object, told.child = child;
			tell(&told);
		}
	}
	SysFreeString(put.text);
	if (t) {
		IAccessibleText_Release(t);
	}
	if (a2) {
		IAccessible2_Release(a2);
	}
	if (SUCCEEDED(com)) {
		CoUninitialize();
	}
}

void hook_hear_live(HWND w) {
	static volatile LONG set;
	static HWND told_to;
	static DWORD looked;
	if (!w) {
		return;
	}
	if (g_hearing) {
		/* A host that came after another is told again. */
		if (GetTickCount() - looked >= LOOK_EVERY_MS) {
			looked = GetTickCount();
			HWND sink = FindWindowW(AURI_MENU_SINK, NULL);
			if (sink && sink != told_to) {
				told_to = sink;
				tell_hearing(w);
			}
		}
		return;
	}
	if (set || InterlockedCompareExchange(&set, 1, 0)) {
		return;
	}
	/* Kept loaded while the program runs: the hook leads here. */
	HMODULE self = NULL;
	if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, (LPCWSTR)(void *)heard, &self)) {
		return;
	}
	if (!hook_teller()) {
		return;
	}
	HWINEVENTHOOK hook = SetWinEventHook(IA2_EVENT_TEXT_INSERTED, IA2_EVENT_TEXT_INSERTED, self, heard, GetCurrentProcessId(), 0, WINEVENT_INCONTEXT);
	if (!hook) {
		return;
	}
	NotifyWinEvent(IA2_EVENT_TEXT_INSERTED, w, PROBE_OBJECT, CHILDID_SELF);
	if (!g_probed) {
		UnhookWinEvent(hook);
		return;
	}
	g_hearing = 1;
	looked = GetTickCount();
	told_to = FindWindowW(AURI_MENU_SINK, NULL);
	tell_hearing(w);
}
