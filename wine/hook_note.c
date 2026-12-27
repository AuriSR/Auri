/* What a program asks a screen reader to say through UI Automation
 * (UiaRaiseNotificationEvent: "Saved", "3 results found"), told to the
 * host (uia_ask.h), which has it said as NVDA says it. Wine's UI
 * Automation tells no other process of it: the hook library takes the
 * call in the program, once the program has UI Automation's library. It
 * takes UiaClientsAreListening too, when it says no client listens, as a
 * program raises its events only when one does (NVDA always listens).
 * Both lead here for as long as the program runs (hook_patch.c). What is
 * said is told by the library's own thread (hook_teller.c): the program's
 * thread may be one the host is waiting for. */
#define COBJMACROS
#include <windows.h>
#include <ole2.h>
#include <uiautomation.h>
#include <stddef.h>
#include <string.h>

#include "uia_ask.h"

/* hook_teller.c */
void hook_tell_later(uint32_t what, const void *told, unsigned size);
/* hook_patch.c */
int hook_take(const char *name, void *to);

/* How often a program without UI Automation's library is looked at again for it. */
#define LOOK_EVERY_MS 1000

static HWND window_given(IRawElementProviderSimple *p) {
	VARIANT v;
	HWND w = NULL;
	VariantInit(&v);
	if (SUCCEEDED(IRawElementProviderSimple_GetPropertyValue(p, UIA_NativeWindowHandlePropertyId, &v)) && V_VT(&v) == VT_I4) {
		w = (HWND)(LONG_PTR)V_I4(&v);
	}
	VariantClear(&v);
	IRawElementProviderSimple *host = NULL;
	if (!w && SUCCEEDED(IRawElementProviderSimple_get_HostRawElementProvider(p, &host)) && host) {
		if (SUCCEEDED(IRawElementProviderSimple_GetPropertyValue(host, UIA_NativeWindowHandlePropertyId, &v)) && V_VT(&v) == VT_I4) {
			w = (HWND)(LONG_PTR)V_I4(&v);
		}
		VariantClear(&v);
		IRawElementProviderSimple_Release(host);
	}
	return w && IsWindow(w) ? w : NULL;
}

/* The window of the element: its own, its fragment root's, or the window the program has active. */
static HWND window_of(IRawElementProviderSimple *p) {
	HWND w = window_given(p);
	IRawElementProviderFragment *f = NULL;
	IRawElementProviderFragmentRoot *root = NULL;
	if (!w && SUCCEEDED(IRawElementProviderSimple_QueryInterface(p, &IID_IRawElementProviderFragment, (void **)&f)) && f) {
		IRawElementProviderSimple *simple = NULL;
		if (SUCCEEDED(IRawElementProviderFragment_get_FragmentRoot(f, &root)) && root) {
			if (SUCCEEDED(IRawElementProviderFragmentRoot_QueryInterface(root, &IID_IRawElementProviderSimple, (void **)&simple)) && simple) {
				w = window_given(simple);
				IRawElementProviderSimple_Release(simple);
			}
			IRawElementProviderFragmentRoot_Release(root);
		}
		IRawElementProviderFragment_Release(f);
	}
	HWND front = GetForegroundWindow();
	DWORD pid = 0;
	GetWindowThreadProcessId(front, &pid);
	return w ? w : GetActiveWindow() ? GetActiveWindow() : pid == GetCurrentProcessId() ? front : NULL;
}

static HRESULT WINAPI noted(IRawElementProviderSimple *p, enum NotificationKind kind, enum NotificationProcessing processing, BSTR text, BSTR activity) {
	(void)kind, (void)activity;
	if (!p) {
		return E_INVALIDARG;
	}
	UINT n = text ? SysStringLen(text) : 0;
	/* No text says nothing; an empty one that takes the place of what was said before asks for silence (libraries
	 * that speak for games stop speech so). */
	if (!text || (!n && processing != NotificationProcessing_ImportantMostRecent && processing != NotificationProcessing_MostRecent)) {
		return S_OK;
	}
	uia_note note;
	n = n < UIA_NOTE_TEXT - 1 ? n : UIA_NOTE_TEXT - 1;
	note.window = (uint64_t)(uintptr_t)window_of(p);
	note.processing = (uint32_t)processing;
	memcpy(note.text, text, n * sizeof(wchar_t));
	note.text[n] = 0;
	hook_tell_later(AURI_UIA_NOTE, &note, (unsigned)(offsetof(uia_note, text) + (n + 1) * sizeof(wchar_t)));
	return S_OK;
}

static BOOL WINAPI listening(void) {
	return TRUE;
}

void hook_take_notes(void) {
	static volatile LONG taken;
	static DWORD looked;
	if (taken || (looked && GetTickCount() - looked < LOOK_EVERY_MS)) {
		return;
	}
	looked = GetTickCount() | 1;
	if (!GetModuleHandleW(L"uiautomationcore.dll") || InterlockedCompareExchange(&taken, 1, 0)) {
		return;
	}
	static int noting;
	/* Not taken while a thread of the program was in its first instructions: tried again later. */
	noting = noting || hook_take("UiaRaiseNotificationEvent", (void *)noted);
	BOOL(WINAPI * listen)(void) = (BOOL(WINAPI *)(void))(void *)GetProcAddress(GetModuleHandleW(L"uiautomationcore.dll"), "UiaClientsAreListening");
	int heard = !listen || listen() || hook_take("UiaClientsAreListening", (void *)listening);
	if (!noting || !heard) {
		InterlockedExchange(&taken, 0);
	}
}
