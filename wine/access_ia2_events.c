/* What IAccessible2 tells of the objects of browsers and the programs made
 * with them: the caret moved, text put in or taken out, a document done
 * loading; and their live regions, said from the text put in them as NVDA
 * says them (its live regions of IAccessible2's, ia2_said.c), not from
 * their name. A browser keeps only the last text it put in: of a program
 * the hook library is in, that text is read in the program as it is told
 * (hook_ia2.c) and told here, and not read here once the event comes. */
#include "access_ia2.h"

#include <stddef.h>
#include <string.h>
#include <wchar.h>

/* Programs whose hook library tells their live regions, and what it told, until the host's loop deals with it. */
#define HEARING 32
#define LIVE_KEPT 16

static struct {
	DWORD pid;
	HANDLE process;
} g_hearing[HEARING];
static ia2_live_told g_live[LIVE_KEPT];
static int g_live_count;

void access_ia2_keep_live(const void *data, size_t size) {
	if (!data || size < offsetof(ia2_live_told, said) + sizeof(wchar_t) || size > sizeof(ia2_live_told)) {
		return;
	}
	if (g_live_count == LIVE_KEPT) {
		memmove(g_live, g_live + 1, sizeof(*g_live) * (LIVE_KEPT - 1));
		g_live_count--;
	}
	ia2_live_told *told = &g_live[g_live_count++];
	memset(told, 0, sizeof(*told));
	memcpy(told, data, size);
	/* Any program may send this: its text ends within it. */
	told->said[ACCESS_TEXT - 1] = 0;
}

static int alive(HANDLE process) {
	return process && WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
}

/* Whether the program's live regions are told by the library in it (a program that ended is not, nor one of its
 * number after it). */
static int hearing(DWORD pid) {
	for (int i = 0; pid && i < HEARING; i++) {
		if (g_hearing[i].pid == pid && alive(g_hearing[i].process)) {
			return 1;
		}
	}
	return 0;
}

static void hears(DWORD pid) {
	int at = -1;
	if (hearing(pid)) {
		return;
	}
	for (int i = 0; i < HEARING && at < 0; i++) {
		at = alive(g_hearing[i].process) ? at : i;
	}
	/* As many programs as that tell theirs: the others' are read here. */
	if (at < 0) {
		return;
	}
	if (g_hearing[at].process) {
		CloseHandle(g_hearing[at].process);
	}
	g_hearing[at].process = OpenProcess(SYNCHRONIZE, FALSE, pid);
	g_hearing[at].pid = g_hearing[at].process ? pid : 0;
}

void access_ia2_deal_live(void) {
	for (int i = 0; i < g_live_count; i++) {
		const ia2_live_told *told = &g_live[i];
		HWND w = (HWND)(uintptr_t)told->window;
		DWORD pid = 0;
		access_object o;
		if (!IsWindow(w) || !GetWindowThreadProcessId(w, &pid) || !pid) {
			continue;
		}
		hears(pid);
		if (told->how != IA2_LIVE_NONE && told->said[0] && access_msaa_from_event(w, told->object, told->child, &o)) {
			access_tell_live(o, told->said, told->how == IA2_LIVE_ASSERTIVE);
		}
	}
	g_live_count = 0;
}

void access_ia2_stop_live(void) {
	for (int i = 0; i < HEARING; i++) {
		if (g_hearing[i].process) {
			CloseHandle(g_hearing[i].process);
		}
		g_hearing[i].pid = 0, g_hearing[i].process = NULL;
	}
	g_live_count = 0;
}

/* Text put in a live region, read here: said unless the library in the program tells it. */
static void live(HWND w, access_object o, IAccessible2 *a2, IAccessibleText *t, const IA2TextSegment *put) {
	static wchar_t said[ACCESS_TEXT];
	DWORD pid = 0;
	GetWindowThreadProcessId(w, &pid);
	int how = hearing(pid) ? IA2_LIVE_NONE : ia2_live_said(a2, t, put, said, ACCESS_TEXT);
	if (how != IA2_LIVE_NONE) {
		access_tell_live(o, said, how == IA2_LIVE_ASSERTIVE);
	}
}

int access_ia2_live_by_text(access_object o) {
	IAccessible2 *a2 = access_ia2_of(o);
	if (a2) {
		IAccessible2_Release(a2);
	}
	return a2 != NULL;
}

/* Units of the object's text as Auri counts them: characters, the text before them read. */
static uint32_t characters_before(IAccessibleText *t, LONG units) {
	static wchar_t before[ACCESS_MOST_TEXT];
	BSTR text = NULL;
	before[0] = 0;
	/* Read as far as there is room; past it each unit is counted as a character, the place itself kept. */
	LONG read = units < ACCESS_MOST_TEXT - 1 ? units : ACCESS_MOST_TEXT - 1;
	if (read > 0 && IAccessibleText_get_text(t, 0, read, &text) == S_OK && text) {
		wcsncpy(before, text, ACCESS_MOST_TEXT - 1);
		before[ACCESS_MOST_TEXT - 1] = 0;
	}
	SysFreeString(text);
	return access_characters(before, units > 0 ? (uint32_t)units : 0);
}

void access_ia2_event(HWND w, DWORD event, LONG object, LONG child) {
	access_object o;
	if (!access_msaa_from_event(w, object, child, &o)) {
		return;
	}
	if (event == IA2_EVENT_DOCUMENT_LOAD_COMPLETE) {
		access_tell(ACCESS_TOLD_DOCUMENT_LOADED, o);
		return;
	}
	IAccessible2 *a2 = access_ia2_of(o);
	IAccessibleText *t = a2 ? ia2_text_of(a2) : NULL;
	if (!t) {
		if (a2) {
			IAccessible2_Release(a2);
		}
		return;
	}
	LONG at = 0;
	IA2TextSegment segment = {0};
	switch (event) {
	case IA2_EVENT_TEXT_CARET_MOVED:
		if (IAccessibleText_get_caretOffset(t, &at) == S_OK && at >= 0) {
			access_tell_at(ACCESS_TOLD_OBJECT_CARET, o, characters_before(t, at), 0, 0);
		}
		break;
	case IA2_EVENT_TEXT_INSERTED:
	case IA2_EVENT_TEXT_REMOVED: {
		int inserted = event == IA2_EVENT_TEXT_INSERTED;
		HRESULT got = inserted ? IAccessibleText_get_newText(t, &segment) : IAccessibleText_get_oldText(t, &segment);
		if (got != S_OK || !segment.text || segment.start < 0) {
			break;
		}
		uint32_t length = access_characters(segment.text, (uint32_t)wcslen(segment.text));
		access_tell_at(inserted ? ACCESS_TOLD_OBJECT_INSERTED : ACCESS_TOLD_OBJECT_DELETED, o, characters_before(t, segment.start), length, 1);
		if (inserted) {
			live(w, o, a2, t, &segment);
		}
		break;
	}
	case IA2_EVENT_TEXT_SELECTION_CHANGED:
		access_tell(ACCESS_TOLD_OBJECT_TEXT_SELECTION, o);
		break;
	}
	SysFreeString(segment.text);
	IAccessibleText_Release(t);
	IAccessible2_Release(a2);
}
