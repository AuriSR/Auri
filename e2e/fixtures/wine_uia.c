/*
 * A window that makes itself accessible through UI Automation alone, as Qt's
 * and WPF's programs do, for the Wine scenarios: a pane holding a field
 * (Value, and Text in e2e/fixtures/wine_uia_text.c), a check box (Toggle), a button (Invoke) and a status line that
 * says what was sent (a live region). Tab moves the focus among the
 * controls, letters are typed into the field at its caret (Left, Right,
 * Home and End move it, with Shift selecting), Space toggles the check box,
 * Enter presses the button. Its window answers WM_GETOBJECT only for UI
 * Automation (UiaRootObjectId), and tells changes only through it.
 */
#define COBJMACROS
#include <windows.h>
#include <ole2.h>
#include <uiautomation.h>

#include <wchar.h>

enum { FIELD, CHECK_BOX, BUTTON, STATUS, CHILDREN, ROOT = CHILDREN };

typedef struct element {
	IRawElementProviderSimple simple;
	IRawElementProviderFragment fragment;
	IRawElementProviderFragmentRoot root;
	IValueProvider value;
	IToggleProvider toggle;
	IInvokeProvider invoke;
	int index;
} element;

static element g_elements[CHILDREN + 1];
static HWND g_window;
static int g_focus = FIELD, g_checked;
static wchar_t g_status[128] = L"Nothing sent yet.";
/* The field's text, its caret and where its selection began (wine_uia_text.c). */
wchar_t g_name[64] = L"Ada";
int g_caret = 3, g_anchor = 3;
IUnknown *field_text(void);

#define OF(p, member) ((element *)((char *)(p) - offsetof(element, member)))

static const wchar_t *name_of(int index) {
	static const wchar_t *names[] = {L"Name", L"Gift wrap", L"Send", NULL, L"Order"};
	return index == STATUS ? g_status : names[index];
}

static long control_type(int index) {
	static const long types[] = {UIA_EditControlTypeId, UIA_CheckBoxControlTypeId, UIA_ButtonControlTypeId, UIA_TextControlTypeId, UIA_PaneControlTypeId};
	return types[index];
}

/* Every interface of an element answers for all of them. */
static HRESULT query(element *e, REFIID iid, void **out) {
	*out = NULL;
	if (IsEqualIID(iid, &IID_IUnknown) || IsEqualIID(iid, &IID_IRawElementProviderSimple)) {
		*out = &e->simple;
	} else if (IsEqualIID(iid, &IID_IRawElementProviderFragment)) {
		*out = &e->fragment;
	} else if (IsEqualIID(iid, &IID_IRawElementProviderFragmentRoot) && e->index == ROOT) {
		*out = &e->root;
	} else {
		return E_NOINTERFACE;
	}
	return S_OK;
}

/* The elements live as long as the program: counting does nothing. */
static ULONG STDMETHODCALLTYPE one(void *self) {
	(void)self;
	return 1;
}

static HRESULT STDMETHODCALLTYPE simple_query(IRawElementProviderSimple *self, REFIID iid, void **out) {
	return query(OF(self, simple), iid, out);
}

static HRESULT STDMETHODCALLTYPE simple_options(IRawElementProviderSimple *self, enum ProviderOptions *options) {
	(void)self;
	*options = ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE simple_pattern(IRawElementProviderSimple *self, PATTERNID pattern, IUnknown **out) {
	element *e = OF(self, simple);
	*out = NULL;
	if (pattern == UIA_ValuePatternId && e->index == FIELD) {
		*out = (IUnknown *)&e->value;
	} else if (pattern == UIA_TextPatternId && e->index == FIELD) {
		*out = field_text();
	} else if (pattern == UIA_TogglePatternId && e->index == CHECK_BOX) {
		*out = (IUnknown *)&e->toggle;
	} else if (pattern == UIA_InvokePatternId && e->index == BUTTON) {
		*out = (IUnknown *)&e->invoke;
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE simple_property(IRawElementProviderSimple *self, PROPERTYID id, VARIANT *v) {
	element *e = OF(self, simple);
	VariantInit(v);
	int control = e->index < STATUS;
	switch (id) {
	case UIA_NamePropertyId:
		V_VT(v) = VT_BSTR;
		V_BSTR(v) = SysAllocString(name_of(e->index));
		break;
	case UIA_ControlTypePropertyId:
		V_VT(v) = VT_I4;
		V_I4(v) = control_type(e->index);
		break;
	case UIA_IsKeyboardFocusablePropertyId:
	case UIA_HasKeyboardFocusPropertyId:
		V_VT(v) = VT_BOOL;
		V_BOOL(v) = control && (id == UIA_IsKeyboardFocusablePropertyId || e->index == g_focus) ? VARIANT_TRUE : VARIANT_FALSE;
		break;
	case UIA_IsEnabledPropertyId:
		V_VT(v) = VT_BOOL;
		V_BOOL(v) = VARIANT_TRUE;
		break;
	case UIA_AccessKeyPropertyId:
		if (e->index == FIELD) {
			V_VT(v) = VT_BSTR;
			V_BSTR(v) = SysAllocString(L"Alt+N");
		}
		break;
	case UIA_LiveSettingPropertyId:
		if (e->index == STATUS) {
			V_VT(v) = VT_I4;
			V_I4(v) = Polite;
		}
		break;
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE simple_host(IRawElementProviderSimple *self, IRawElementProviderSimple **host) {
	*host = NULL;
	return OF(self, simple)->index == ROOT ? UiaHostProviderFromHwnd(g_window, host) : S_OK;
}

static IRawElementProviderSimpleVtbl simple_vtbl = {
	simple_query, (void *)one, (void *)one, simple_options, simple_pattern, simple_property, simple_host,
};

static HRESULT STDMETHODCALLTYPE fragment_query(IRawElementProviderFragment *self, REFIID iid, void **out) {
	return query(OF(self, fragment), iid, out);
}

static HRESULT STDMETHODCALLTYPE fragment_navigate(IRawElementProviderFragment *self, enum NavigateDirection direction, IRawElementProviderFragment **out) {
	int i = OF(self, fragment)->index, to = -1;
	switch (direction) {
	case NavigateDirection_Parent: to = i == ROOT ? -1 : ROOT; break;
	case NavigateDirection_FirstChild: to = i == ROOT ? 0 : -1; break;
	case NavigateDirection_LastChild: to = i == ROOT ? CHILDREN - 1 : -1; break;
	case NavigateDirection_NextSibling: to = i < CHILDREN - 1 ? i + 1 : -1; break;
	case NavigateDirection_PreviousSibling: to = i > 0 && i < ROOT ? i - 1 : -1; break;
	}
	*out = to < 0 ? NULL : &g_elements[to].fragment;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE fragment_runtime_id(IRawElementProviderFragment *self, SAFEARRAY **out) {
	int i = OF(self, fragment)->index;
	*out = NULL;
	if (i == ROOT) {
		return S_OK;
	}
	*out = SafeArrayCreateVector(VT_I4, 0, 2);
	LONG at = 0, id = UiaAppendRuntimeId, number = i + 1;
	SafeArrayPutElement(*out, &at, &id);
	at = 1;
	SafeArrayPutElement(*out, &at, &number);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE fragment_bounds(IRawElementProviderFragment *self, struct UiaRect *out) {
	int i = OF(self, fragment)->index;
	RECT r;
	GetWindowRect(g_window, &r);
	memset(out, 0, sizeof(*out));
	if (i != ROOT) {
		out->left = r.left + 20;
		out->top = r.top + 40 + 40 * i;
		out->width = 200;
		out->height = 30;
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE fragment_embedded(IRawElementProviderFragment *self, SAFEARRAY **out) {
	(void)self;
	*out = NULL;
	return S_OK;
}

static void focus_on(int index);

static HRESULT STDMETHODCALLTYPE fragment_focus(IRawElementProviderFragment *self) {
	int i = OF(self, fragment)->index;
	if (i < STATUS) {
		focus_on(i);
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE fragment_root(IRawElementProviderFragment *self, IRawElementProviderFragmentRoot **out) {
	(void)self;
	*out = &g_elements[ROOT].root;
	return S_OK;
}

static IRawElementProviderFragmentVtbl fragment_vtbl = {
	fragment_query, (void *)one, (void *)one, fragment_navigate, fragment_runtime_id, fragment_bounds, fragment_embedded, fragment_focus, fragment_root,
};

static HRESULT STDMETHODCALLTYPE root_query(IRawElementProviderFragmentRoot *self, REFIID iid, void **out) {
	return query(OF(self, root), iid, out);
}

static HRESULT STDMETHODCALLTYPE root_at(IRawElementProviderFragmentRoot *self, double x, double y, IRawElementProviderFragment **out) {
	(void)self;
	RECT r;
	GetWindowRect(g_window, &r);
	int i = ((int)y - r.top - 40) / 40;
	*out = (int)x >= r.left + 20 && (int)x < r.left + 220 && i >= 0 && i < CHILDREN ? &g_elements[i].fragment : NULL;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE root_focus(IRawElementProviderFragmentRoot *self, IRawElementProviderFragment **out) {
	(void)self;
	*out = GetFocus() == g_window ? &g_elements[g_focus].fragment : NULL;
	return S_OK;
}

static IRawElementProviderFragmentRootVtbl root_vtbl = {root_query, (void *)one, (void *)one, root_at, root_focus};

static HRESULT STDMETHODCALLTYPE value_query(IValueProvider *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IValueProvider) || IsEqualIID(iid, &IID_IUnknown)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static void value_changed(const wchar_t *before);

static HRESULT STDMETHODCALLTYPE value_set(IValueProvider *self, LPCWSTR value) {
	(void)self;
	wchar_t before[64];
	wcscpy(before, g_name);
	lstrcpynW(g_name, value, ARRAYSIZE(g_name));
	g_caret = g_anchor = (int)wcslen(g_name);
	value_changed(before);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE value_get(IValueProvider *self, BSTR *out) {
	(void)self;
	*out = SysAllocString(g_name);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE value_read_only(IValueProvider *self, BOOL *out) {
	(void)self;
	*out = FALSE;
	return S_OK;
}

static IValueProviderVtbl value_vtbl = {value_query, (void *)one, (void *)one, value_set, value_get, value_read_only};

static HRESULT STDMETHODCALLTYPE toggle_query(IToggleProvider *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IToggleProvider) || IsEqualIID(iid, &IID_IUnknown)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static void toggled(void);

static HRESULT STDMETHODCALLTYPE toggle_toggle(IToggleProvider *self) {
	(void)self;
	toggled();
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE toggle_state(IToggleProvider *self, enum ToggleState *out) {
	(void)self;
	*out = g_checked ? ToggleState_On : ToggleState_Off;
	return S_OK;
}

static IToggleProviderVtbl toggle_vtbl = {toggle_query, (void *)one, (void *)one, toggle_toggle, toggle_state};

static HRESULT STDMETHODCALLTYPE invoke_query(IInvokeProvider *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IInvokeProvider) || IsEqualIID(iid, &IID_IUnknown)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static void sent(void);

static HRESULT STDMETHODCALLTYPE invoke_invoke(IInvokeProvider *self) {
	(void)self;
	sent();
	return S_OK;
}

static IInvokeProviderVtbl invoke_vtbl = {invoke_query, (void *)one, (void *)one, invoke_invoke};

static void property_changed(int index, PROPERTYID id, VARIANT before, VARIANT now) {
	UiaRaiseAutomationPropertyChangedEvent(&g_elements[index].simple, id, before, now);
}

IRawElementProviderSimple *field_element(void) {
	return &g_elements[FIELD].simple;
}

void caret_moved(void) {
	UiaRaiseAutomationEvent(&g_elements[FIELD].simple, UIA_Text_TextSelectionChangedEventId);
}

/* The caret moved by a key: with Shift, the selection's start stays where it was. */
static void move_caret(int to) {
	int length = (int)wcslen(g_name);
	g_caret = to < 0 ? 0 : to > length ? length : to;
	g_anchor = GetKeyState(VK_SHIFT) < 0 ? g_anchor : g_caret;
	caret_moved();
}

static void focus_on(int index) {
	g_focus = index;
	UiaRaiseAutomationEvent(&g_elements[index].simple, UIA_AutomationFocusChangedEventId);
}

static void value_changed(const wchar_t *before) {
	VARIANT was, is;
	V_VT(&was) = V_VT(&is) = VT_BSTR;
	V_BSTR(&was) = SysAllocString(before);
	V_BSTR(&is) = SysAllocString(g_name);
	property_changed(FIELD, UIA_ValueValuePropertyId, was, is);
	VariantClear(&was);
	VariantClear(&is);
}

static void toggled(void) {
	VARIANT was, is;
	V_VT(&was) = V_VT(&is) = VT_I4;
	V_I4(&was) = g_checked ? ToggleState_On : ToggleState_Off;
	g_checked = !g_checked;
	V_I4(&is) = g_checked ? ToggleState_On : ToggleState_Off;
	property_changed(CHECK_BOX, UIA_ToggleToggleStatePropertyId, was, is);
}

static void sent(void) {
	_snwprintf(g_status, ARRAYSIZE(g_status), L"Sent an order for %ls%ls.", g_name, g_checked ? L", gift wrapped" : L"");
	g_status[ARRAYSIZE(g_status) - 1] = 0;
	UiaRaiseAutomationEvent(&g_elements[STATUS].simple, UIA_LiveRegionChangedEventId);
}

/* What the program asks a screen reader to say, as Windows' own programs do ("3 results found"). */
static void notify(const wchar_t *what, enum NotificationProcessing processing) {
	BSTR text = SysAllocString(what), activity = SysAllocString(L"prices");
	UiaRaiseNotificationEvent(&g_elements[ROOT].simple, NotificationKind_ActionCompleted, processing, text, activity);
	SysFreeString(text);
	SysFreeString(activity);
}

static LRESULT CALLBACK procedure(HWND window, UINT message, WPARAM w, LPARAM l) {
	switch (message) {
	case WM_GETOBJECT:
		if ((LONG)l == UiaRootObjectId) {
			return UiaReturnRawElementProvider(window, w, l, &g_elements[ROOT].simple);
		}
		break;
	case WM_SETFOCUS:
		focus_on(g_focus);
		return 0;
	case WM_KEYDOWN:
		if (w == VK_TAB) {
			focus_on(GetKeyState(VK_SHIFT) < 0 ? (g_focus + STATUS - 1) % STATUS : (g_focus + 1) % STATUS);
		} else if (w == VK_SPACE && g_focus == CHECK_BOX) {
			toggled();
		} else if (w == VK_RETURN && g_focus == BUTTON) {
			sent();
		} else if (w == VK_F5) {
			notify(L"Prices updated", NotificationProcessing_All);
		} else if (w == VK_F6) {
			/* Silence asked for, as libraries that speak for games do, then something in place of what is said. */
			notify(L"", NotificationProcessing_ImportantMostRecent);
			notify(L"Order on hold", NotificationProcessing_ImportantMostRecent);
		} else if (w == VK_BACK && g_focus == FIELD && g_caret > 0) {
			wchar_t before[64];
			wcscpy(before, g_name);
			memmove(g_name + g_caret - 1, g_name + g_caret, (wcslen(g_name) - (size_t)g_caret + 1) * sizeof(wchar_t));
			g_caret = g_anchor = g_caret - 1;
			value_changed(before);
		} else if (g_focus == FIELD && (w == VK_LEFT || w == VK_RIGHT || w == VK_HOME || w == VK_END)) {
			move_caret(w == VK_LEFT ? g_caret - 1 : w == VK_RIGHT ? g_caret + 1 : w == VK_HOME ? 0 : (int)wcslen(g_name));
		}
		return 0;
	case WM_CHAR:
		if (g_focus == FIELD && w >= L' ' && wcslen(g_name) < ARRAYSIZE(g_name) - 1) {
			wchar_t before[64];
			wcscpy(before, g_name);
			memmove(g_name + g_caret + 1, g_name + g_caret, (wcslen(g_name) - (size_t)g_caret + 1) * sizeof(wchar_t));
			g_name[g_caret] = (wchar_t)w;
			g_caret = g_anchor = g_caret + 1;
			value_changed(before);
		}
		return 0;
	case WM_DESTROY:
		UiaReturnRawElementProvider(window, 0, 0, NULL);
		PostQuitMessage(0);
		return 0;
	}
	return DefWindowProcW(window, message, w, l);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR command, int show) {
	(void)previous, (void)command;
	OleInitialize(NULL);
	for (int i = 0; i <= CHILDREN; i++) {
		g_elements[i] = (element){{&simple_vtbl}, {&fragment_vtbl}, {&root_vtbl}, {&value_vtbl}, {&toggle_vtbl}, {&invoke_vtbl}, i};
	}
	WNDCLASSW c = {0};
	c.lpfnWndProc = procedure;
	c.hInstance = instance;
	c.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
	c.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1);
	c.lpszClassName = L"AuriUiaForm";
	RegisterClassW(&c);
	g_window = CreateWindowExW(0, L"AuriUiaForm", L"Auri UIA Form", WS_OVERLAPPEDWINDOW, 100, 100, 400, 300, NULL, NULL, instance, NULL);
	ShowWindow(g_window, show);
	MSG m;
	while (GetMessageW(&m, NULL, 0, 0) > 0) {
		TranslateMessage(&m);
		DispatchMessageW(&m);
	}
	OleUninitialize();
	return 0;
}
