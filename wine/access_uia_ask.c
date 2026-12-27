/* What only the program can say of an element of UI Automation's (its
 * value, its patterns' states) or do with it (its default action, its
 * value set), asked of the hook library in it (uia_ask.h): of a window
 * whose thread the library hooks, as the window in front's is. */
#define COBJMACROS
#include "access.h"
#include "access_uia.h"
#include "uia_ask.h"

#include <stdio.h>
#include <string.h>

static HANDLE g_mapping;
static uia_ask *g_ask;
static UINT g_message;
static uint32_t g_request;

static int ready(void) {
	if (g_ask) {
		return 1;
	}
	wchar_t name[64];
	swprintf(name, ARRAYSIZE(name), UIA_ASK_MAPPING, (unsigned long)GetCurrentProcessId());
	g_mapping = CreateFileMappingW(INVALID_HANDLE_VALUE, NULL, PAGE_READWRITE, 0, sizeof(uia_ask), name);
	g_ask = g_mapping ? MapViewOfFile(g_mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) : NULL;
	/* One of that name made before, by a program, smaller: not used. */
	MEMORY_BASIC_INFORMATION view;
	if (g_ask && (!VirtualQuery(g_ask, &view, sizeof(view)) || view.RegionSize < sizeof(uia_ask))) {
		UnmapViewOfFile(g_ask);
		CloseHandle(g_mapping);
		g_ask = NULL, g_mapping = NULL;
	}
	g_message = RegisterWindowMessageW(UIA_ASK_MESSAGE);
	return g_ask != NULL;
}

/* Asked of the program about what `id` names, with a text or a number; false when it did not answer (no hook library
 * in it, or nothing so named). */
static int ask_with(HWND w, const int32_t *id, uint32_t id_length, uint32_t what, const wchar_t *text, int32_t number, uia_ask *answer) {
	if (!ready() || id_length > UIA_ASK_MOST_ID) {
		return 0;
	}
	g_ask->magic = UIA_ASK_MAGIC, g_ask->request = ++g_request, g_ask->status = UIA_ASKED, g_ask->what = what;
	g_ask->window = (uint64_t)(uintptr_t)w;
	g_ask->id_length = id_length;
	memcpy(g_ask->id, id, sizeof(int32_t) * id_length);
	g_ask->text[0] = 0;
	if (text) {
		lstrcpynW(g_ask->text, text, UIA_ASK_MOST_TEXT);
	}
	g_ask->has = 0, g_ask->done = 0, g_ask->toggle = number, g_ask->answered = 0;
	MemoryBarrier();
	DWORD_PTR unused = 0;
	SendMessageTimeoutW(w, g_message, g_request, (LPARAM)GetCurrentProcessId(), SMTO_ABORTIFHUNG | SMTO_BLOCK, ACCESS_ANSWER_MS, &unused);
	MemoryBarrier();
	if (g_ask->status != UIA_ANSWERED || g_ask->request != g_request || g_ask->answered != g_request) {
		return 0;
	}
	memcpy(answer, g_ask, sizeof(*answer));
	return 1;
}

static int ask(HWND w, const int32_t *id, uint32_t id_length, uint32_t what, const wchar_t *text, uia_ask *answer) {
	return ask_with(w, id, id_length, what, text, 0, answer);
}

/* Asked of the program about an element of UI Automation's, by its runtime id. */
static int access_uia_ask_with(HWND w, IUIAutomationElement *e, uint32_t what, const wchar_t *text, int32_t number, uia_ask *answer) {
	SAFEARRAY *id = access_uia_runtime_id(e);
	LONG low = 0, high = -1;
	int32_t *numbers = NULL;
	int answered = id && SUCCEEDED(SafeArrayGetLBound(id, 1, &low)) && SUCCEEDED(SafeArrayGetUBound(id, 1, &high)) && high >= low &&
		high - low + 1 <= UIA_ASK_MOST_ID && SUCCEEDED(SafeArrayAccessData(id, (void **)&numbers));
	if (answered) {
		answered = ask_with(w, numbers, (uint32_t)(high - low + 1), what, text, number, answer);
		SafeArrayUnaccessData(id);
	}
	if (id) {
		SafeArrayDestroy(id);
	}
	return answered;
}

static int access_uia_ask(HWND w, IUIAutomationElement *e, uint32_t what, const wchar_t *text, uia_ask *answer) {
	return access_uia_ask_with(w, e, what, text, 0, answer);
}

int access_uia_text_of(HWND w, IUIAutomationElement *e, wchar_t *out, int room, uint32_t *start, uint32_t *end, uint32_t *caret) {
	static uia_ask answer;
	if (!access_uia_ask(w, e, UIA_ASK_TEXT, NULL, &answer) || !answer.has) {
		return 0;
	}
	answer.text[UIA_ASK_MOST_TEXT - 1] = 0;
	lstrcpynW(out, answer.text, room);
	/* Told in characters, as an edit's are (access_text.c). */
	*start = access_characters(out, (uint32_t)answer.toggle);
	*end = access_characters(out, (uint32_t)answer.expand);
	*caret = access_characters(out, (uint32_t)answer.done);
	return 1;
}

int access_uia_put_caret(HWND w, IUIAutomationElement *e, int32_t offset) {
	static wchar_t text[UIA_ASK_MOST_TEXT];
	static uia_ask answer;
	uint32_t start, end, caret;
	if (offset < 0 || !access_uia_text_of(w, e, text, UIA_ASK_MOST_TEXT, &start, &end, &caret)) {
		return 0;
	}
	return access_uia_ask_with(w, e, UIA_ASK_PUT_CARET, NULL, (int32_t)access_units(text, (uint32_t)offset), &answer) && answer.done;
}

int access_is_copied(access_object o) {
	return ((uint64_t)o.item >> 32) == 0xC0000000u;
}

/* The page last acted on, whose copies are made anew (access_poll.c). */
static HWND g_touched;

int access_page_act(access_object o, int focus) {
	static uia_ask answer;
	int32_t at = (int32_t)(uint32_t)o.item;
	int done = ask(o.window, &at, 1, focus ? UIA_ASK_PAGE_FOCUS : UIA_ASK_PAGE_CLICK, NULL, &answer) && answer.done;
	g_touched = done ? o.window : g_touched;
	return done;
}

int access_page_touched(HWND w) {
	int touched = w == g_touched;
	g_touched = touched ? NULL : g_touched;
	return touched;
}

uint32_t access_page_stamp(HWND w, int *loaded, int32_t *count, wchar_t *title, int room) {
	static uia_ask answer;
	*loaded = 0, *count = 0;
	if (!ask(w, NULL, 0, UIA_ASK_PAGE_STAMP, NULL, &answer)) {
		return 0;
	}
	*loaded = answer.done, *count = answer.toggle;
	if (title) {
		answer.text[UIA_ASK_MOST_TEXT - 1] = 0;
		lstrcpynW(title, answer.text, room);
	}
	return answer.has;
}

int access_page_active(HWND w, int32_t *record, uint32_t *state, int32_t *from, int32_t *caret, wchar_t *text, int room) {
	static uia_ask answer;
	if (!ask(w, NULL, 0, UIA_ASK_PAGE_ACTIVE, NULL, &answer) || !answer.done) {
		return 0;
	}
	answer.text[UIA_ASK_MOST_TEXT - 1] = 0;
	*record = answer.expand, *state = answer.has, *caret = answer.toggle, *from = (int32_t)answer.range;
	lstrcpynW(text, answer.text, room);
	return 1;
}

HWND access_page_of(HWND w) {
	for (HWND up = w; up; up = GetAncestor(up, GA_PARENT)) {
		if (access_is_page(up)) {
			return up;
		}
	}
	return NULL;
}

static BOOL CALLBACK find_page(HWND w, LPARAM found) {
	if (access_is_page(w) && IsWindowVisible(w)) {
		*(HWND *)found = w;
		return FALSE;
	}
	return TRUE;
}

/* A window of the web browser control's own, which shows the page it holds (Wine leaves the focus on it in a
 * program that embeds the control, as the help viewer does). */
int access_holds_page(HWND w) {
	wchar_t name[32];
	return GetClassNameW(w, name, ARRAYSIZE(name)) && (!wcscmp(name, L"Shell Embedding") || !wcscmp(name, L"Shell DocObject View"));
}

int access_page_focus(HWND w, access_object *out) {
	/* A window that has the focus itself and shows a page (Wine's Internet Explorer leaves the focus on its
	 * window): the page, which it is there to show. Else the page's window, or one of the browser's inside it. */
	HWND page = NULL;
	if (!access_parent_window(w) || access_holds_page(w)) {
		EnumChildWindows(w, find_page, (LPARAM)&page);
	}
	page = page ? page : access_page_of(w);
	if (!page) {
		return 0;
	}
	/* The element of its copy that has the focus, by its record, or the page itself. */
	int32_t record, from, caret;
	uint32_t state;
	wchar_t value[2];
	*out = (access_object){page, 0};
	if (access_page_active(page, &record, &state, &from, &caret, value, 2) && record > 0) {
		out->item = ACCESS_COPY_TAG | record;
	}
	return 1;
}

int access_page_text(access_object o, wchar_t *text, int room, uint32_t *start, uint32_t *end, uint32_t *caret) {
	int32_t record, from, at;
	uint32_t state;
	if (!access_is_copied(o) || !access_page_active(o.window, &record, &state, &from, &at, text, room) || record != (int32_t)(uint32_t)o.item) {
		return 0;
	}
	uint32_t units = (uint32_t)wcslen(text);
	/* Not known: at the end, where what is typed goes. */
	at = at >= 0 && (uint32_t)at <= units ? at : (int32_t)units;
	from = from >= 0 && (uint32_t)from <= units ? from : at;
	*caret = access_characters(text, (uint32_t)at);
	*start = access_characters(text, (uint32_t)(from < at ? from : at));
	*end = access_characters(text, (uint32_t)(from < at ? at : from));
	return 1;
}

void access_uia_ask_stop(void) {
	if (g_ask) {
		UnmapViewOfFile(g_ask);
		g_ask = NULL;
	}
	if (g_mapping) {
		CloseHandle(g_mapping);
		g_mapping = NULL;
	}
}

/* What the program says of the element, asked again when what it said is older than this. */
#define FACTS_KEPT_MS 150

void access_uia_forget_facts(uia_facts *kept) {
	SysFreeString(kept->value);
	memset(kept, 0, sizeof(*kept));
}

static const uia_facts *facts_of(HWND w, IUIAutomationElement *e, uia_facts *kept) {
	if (kept->known && GetTickCount() - kept->at < FACTS_KEPT_MS) {
		return kept;
	}
	static uia_ask answer;
	access_uia_forget_facts(kept);
	kept->at = GetTickCount();
	if (!access_uia_ask(w, e, UIA_ASK_FACTS, NULL, &answer)) {
		return NULL;
	}
	kept->known = 1, kept->has = answer.has, kept->toggle = answer.toggle, kept->expand = answer.expand, kept->range = answer.range;
	answer.text[UIA_ASK_MOST_TEXT - 1] = 0;
	kept->value = (answer.has & UIA_HAS_VALUE) && answer.text[0] ? SysAllocString(answer.text) : NULL;
	return kept;
}

HRESULT access_uia_value_of(HWND w, IUIAutomationElement *e, uia_facts *kept, BSTR *out) {
	if (access_uia_value(e, out) == S_OK && *out) {
		return S_OK;
	}
	const uia_facts *f = facts_of(w, e, kept);
	if (f && f->value) {
		*out = SysAllocString(f->value);
		return S_OK;
	}
	if (f && (f->has & UIA_HAS_RANGE)) {
		wchar_t number[32];
		_snwprintf(number, ARRAYSIZE(number), L"%g", f->range);
		number[ARRAYSIZE(number) - 1] = 0;
		*out = SysAllocString(number);
		return S_OK;
	}
	return S_FALSE;
}

LONG access_uia_state_of(HWND w, IUIAutomationElement *e, uia_facts *kept) {
	LONG s = access_uia_state(e);
	const uia_facts *f = facts_of(w, e, kept);
	if (!f) {
		return s;
	}
	/* The program's word on its patterns' states over Wine's. */
	if (f->has & UIA_HAS_TOGGLE) {
		s &= ~(STATE_SYSTEM_CHECKED | STATE_SYSTEM_MIXED);
		s |= f->toggle == ToggleState_On ? STATE_SYSTEM_CHECKED : f->toggle == ToggleState_Indeterminate ? STATE_SYSTEM_MIXED : 0;
	}
	if (f->has & UIA_HAS_EXPAND) {
		s &= ~(STATE_SYSTEM_EXPANDED | STATE_SYSTEM_COLLAPSED);
		if (f->expand == ExpandCollapseState_Expanded || f->expand == ExpandCollapseState_PartiallyExpanded) {
			s |= STATE_SYSTEM_EXPANDED;
		} else if (f->expand == ExpandCollapseState_Collapsed) {
			s |= STATE_SYSTEM_COLLAPSED;
		}
	}
	if (f->has & UIA_HAS_SELECTION_ITEM) {
		s |= STATE_SYSTEM_SELECTABLE | (f->has & UIA_IS_SELECTED ? STATE_SYSTEM_SELECTED : 0);
	}
	if (f->has & UIA_HAS_VALUE) {
		s = (s & ~STATE_SYSTEM_READONLY) | (f->has & UIA_IS_READ_ONLY ? STATE_SYSTEM_READONLY : 0);
	}
	return s;
}

HRESULT access_uia_do(HWND w, IUIAutomationElement *e, uia_facts *kept) {
	static uia_ask answer;
	if (SUCCEEDED(access_uia_act(e))) {
		return S_OK;
	}
	access_uia_forget_facts(kept);
	return access_uia_ask(w, e, UIA_ASK_ACT, NULL, &answer) && answer.done ? S_OK : DISP_E_MEMBERNOTFOUND;
}

HRESULT access_uia_set_value(HWND w, IUIAutomationElement *e, uia_facts *kept, const wchar_t *text) {
	static uia_ask answer;
	access_uia_forget_facts(kept);
	return access_uia_ask(w, e, UIA_ASK_SET_VALUE, text ? text : L"", &answer) && answer.done ? S_OK : E_NOTIMPL;
}
