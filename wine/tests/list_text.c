/*
 * The host reads an item of a list box, and the choice of a combo box's
 * list, of another program (access_list.c): what the program answers is
 * never written past the room the host has, whatever length it says the
 * item is, and as many times as it is asked. Run as itself with `program`,
 * it is that program: its lists answer the length asked first with a short
 * one and every length asked after with a long one, which Wine copies the
 * text by. Run with no argument, it reads them (wine/tests/run.sh).
 */
#include "access.h"

#include <stdio.h>
#include <string.h>
#include <wchar.h>

/* The host's (access_read.c). */
LRESULT access_ask(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	DWORD_PTR answer = 0;
	if (!SendMessageTimeoutW(w, message, wp, lp, SMTO_ABORTIFHUNG, ACCESS_ANSWER_MS, &answer)) {
		return -1;
	}
	return (LRESULT)answer;
}

#define LONG_TEXT 3000
enum { HONEST_LIST = 1, LYING_LIST, UNANSWERED_LIST, LONG_LIST, HONEST_COMBO, LYING_COMBO, CONTROLS };
/* Asked of the program's window: how many texts the control `wParam` was asked for; its counts started again. */
#define ASKED_TEXTS (WM_APP + 1)
#define START_AGAIN (WM_APP + 2)

static WNDPROC g_was[CONTROLS];
static LONG g_lengths[CONTROLS], g_texts[CONTROLS];

static LRESULT CALLBACK lying(HWND w, UINT m, WPARAM wp, LPARAM lp) {
	int id = GetDlgCtrlID(w);
	int list = id == LYING_LIST || id == UNANSWERED_LIST;
	if (m == (UINT)(list ? LB_GETTEXTLEN : CB_GETLBTEXTLEN)) {
		LONG asked = InterlockedIncrement(&g_lengths[id]);
		return asked > 1 ? LONG_TEXT : id == UNANSWERED_LIST ? -1 : 3;
	}
	if (m == (UINT)(list ? LB_GETTEXT : CB_GETLBTEXT)) {
		InterlockedIncrement(&g_texts[id]);
		wchar_t *out = (wchar_t *)lp;
		for (int i = 0; i < LONG_TEXT; i++) {
			out[i] = L'A';
		}
		out[LONG_TEXT] = 0;
		return LONG_TEXT;
	}
	return CallWindowProcW(g_was[id], w, m, wp, lp);
}

static LRESULT CALLBACK program_window(HWND w, UINT m, WPARAM wp, LPARAM lp) {
	if (m == ASKED_TEXTS && wp < CONTROLS) {
		return g_texts[wp];
	}
	if (m == START_AGAIN && wp < CONTROLS) {
		g_lengths[wp] = g_texts[wp] = 0;
		return 0;
	}
	return DefWindowProcW(w, m, wp, lp);
}

static HWND control(HWND parent, int id, const wchar_t *kind, DWORD style, const wchar_t *text, int lies) {
	HWND c = CreateWindowW(kind, NULL, WS_CHILD | WS_VISIBLE | style, 0, 30 * id, 200, 100, parent, (HMENU)(INT_PTR)id, NULL, NULL);
	int list = !wcscmp(kind, L"ListBox");
	SendMessageW(c, list ? LB_ADDSTRING : CB_ADDSTRING, 0, (LPARAM)text);
	if (!list) {
		SendMessageW(c, CB_SETCURSEL, 0, 0);
	}
	if (lies) {
		g_was[id] = (WNDPROC)SetWindowLongPtrW(c, GWLP_WNDPROC, (LONG_PTR)lying);
	}
	return c;
}

static int program(void) {
	WNDCLASSW k = {0};
	k.lpfnWndProc = program_window, k.lpszClassName = L"AuriListTextProgram", k.hInstance = GetModuleHandleW(NULL);
	RegisterClassW(&k);
	HWND w = CreateWindowW(k.lpszClassName, L"lists", WS_OVERLAPPEDWINDOW, 0, 0, 300, 400, NULL, NULL, k.hInstance, NULL);
	static wchar_t long_item[2000];
	wmemset(long_item, L'B', ARRAYSIZE(long_item) - 1);
	control(w, HONEST_LIST, L"ListBox", 0, L"Apples", 0);
	control(w, LYING_LIST, L"ListBox", 0, L"abc", 1);
	control(w, UNANSWERED_LIST, L"ListBox", 0, L"abc", 1);
	control(w, LONG_LIST, L"ListBox", 0, long_item, 0);
	control(w, HONEST_COMBO, L"ComboBox", CBS_DROPDOWNLIST, L"Blue", 0);
	control(w, LYING_COMBO, L"ComboBox", CBS_DROPDOWNLIST, L"abc", 1);
	MSG msg;
	while (GetMessageW(&msg, NULL, 0, 0) > 0) {
		DispatchMessageW(&msg);
	}
	return 0;
}

static int g_failed;

static void check(int ok, const char *what) {
	printf("%s: %s\n", ok ? "ok" : "FAILED", what);
	g_failed |= !ok;
}

/* The text the host reads of control `id`, into room for ACCESS_TEXT characters followed by more that must stay as they are. */
static void read_into(HWND top, int id, const wchar_t *expected, const char *what) {
	static struct {
		wchar_t text[ACCESS_TEXT];
		wchar_t after[2 * LONG_TEXT];
	} s;
	HWND c = GetDlgItem(top, id);
	int list = id < HONEST_COMBO;
	wmemset(s.text, L'?', ACCESS_TEXT);
	wmemset(s.after, L'Z', ARRAYSIZE(s.after));
	SendMessageW(top, START_AGAIN, (WPARAM)id, 0);
	if (list) {
		access_list_text(c, LB_GETTEXTLEN, LB_GETTEXT, 0, s.text, ACCESS_TEXT);
	} else {
		access_list_text(c, CB_GETLBTEXTLEN, CB_GETLBTEXT, 0, s.text, ACCESS_TEXT);
	}
	int kept = 1;
	for (size_t i = 0; i < ARRAYSIZE(s.after); i++) {
		kept &= s.after[i] == L'Z';
	}
	char line[160];
	snprintf(line, sizeof(line), "%s: read as expected", what);
	check(!wcscmp(s.text, expected), line);
	snprintf(line, sizeof(line), "%s: nothing written past the room", what);
	check(kept, line);
}

int wmain(int argc, wchar_t **argv) {
	if (argc > 1 && !wcscmp(argv[1], L"program")) {
		return program();
	}
	STARTUPINFOW si = {sizeof(si)};
	PROCESS_INFORMATION pi;
	wchar_t command[MAX_PATH + 32];
	swprintf(command, ARRAYSIZE(command), L"\"%ls\" program", argv[0]);
	if (!CreateProcessW(NULL, command, NULL, NULL, FALSE, 0, NULL, NULL, &si, &pi)) {
		printf("FAILED: the program was not started\n");
		return 1;
	}
	HWND top = NULL;
	for (int i = 0; i < 400 && !top; i++) {
		Sleep(50);
		top = FindWindowW(L"AuriListTextProgram", NULL);
	}
	check(top != NULL, "the program's window is there");
	if (top) {
		read_into(top, HONEST_LIST, L"Apples", "a list box's item");
		read_into(top, LYING_LIST, L"", "a list box's item longer than it said");
		read_into(top, UNANSWERED_LIST, L"", "a list box's item whose length is not answered");
		check(SendMessageW(top, ASKED_TEXTS, UNANSWERED_LIST, 0) == 0, "an item whose length is not answered is not asked for");
		read_into(top, LONG_LIST, L"", "a list box's item longer than the room");
		read_into(top, HONEST_COMBO, L"Blue", "a combo box's choice");
		read_into(top, LYING_COMBO, L"", "a combo box's choice longer than it said");
		check(IsWindow(top), "the program still runs");
	}
	TerminateProcess(pi.hProcess, 0);
	CloseHandle(pi.hProcess);
	CloseHandle(pi.hThread);
	printf(g_failed ? "list_text: FAILED\n" : "list_text: all passed\n");
	return g_failed;
}
