/* A control that draws itself and tells what it is through an IAccessible
 * of its own (MSAA), as a program's own controls and a toolkit's windows
 * do, for Auri to read under Wine (e2e/harness/scenario_wine_access.sh):
 * a list of three fruits, chosen with the arrow keys, below a field. The
 * list says which item has the focus as it moves (EVENT_OBJECT_FOCUS with
 * the item's child id), takes the focus as it is asked to (accSelect),
 * and finds the item at a point (accHitTest). F2 says how many were
 * picked in a status line, a live region (EVENT_OBJECT_LIVEREGIONCHANGED);
 * F3 raises an alert, a part of the list it does not list (child 4, of
 * the alert role, EVENT_SYSTEM_ALERT). Escape ends it. */
#define COBJMACROS
#include <windows.h>
#include <oleacc.h>

#define ROW 20

static const wchar_t *const fruits[] = {L"Apple", L"Banana", L"Cherry"};
static HWND g_list, g_status;
static LONG g_current = 1;

static HRESULT text(const wchar_t *t, BSTR *out) {
	*out = t ? SysAllocString(t) : NULL;
	return t ? S_OK : S_FALSE;
}

static LONG child_of(VARIANT v) {
	return V_VT(&v) == VT_I4 && V_I4(&v) >= 0 && V_I4(&v) <= 4 ? V_I4(&v) : -1;
}

static void moved(LONG to) {
	g_current = to;
	InvalidateRect(g_list, NULL, TRUE);
	NotifyWinEvent(EVENT_OBJECT_FOCUS, g_list, OBJID_CLIENT, g_current);
}

static HRESULT STDMETHODCALLTYPE query(IAccessible *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_IUnknown) || IsEqualIID(iid, &IID_IDispatch) || IsEqualIID(iid, &IID_IAccessible)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}
static ULONG STDMETHODCALLTYPE add_ref(IAccessible *self) {
	(void)self;
	return 2;
}
static ULONG STDMETHODCALLTYPE release(IAccessible *self) {
	(void)self;
	return 1;
}
static HRESULT STDMETHODCALLTYPE type_info_count(IAccessible *self, UINT *n) {
	(void)self;
	*n = 0;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE type_info(IAccessible *self, UINT i, LCID l, ITypeInfo **t) {
	(void)self, (void)i, (void)l, (void)t;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE ids(IAccessible *self, REFIID r, LPOLESTR *n, UINT c, LCID l, DISPID *d) {
	(void)self, (void)r, (void)n, (void)c, (void)l, (void)d;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE invoke(IAccessible *self, DISPID d, REFIID r, LCID l, WORD f, DISPPARAMS *p, VARIANT *v, EXCEPINFO *e, UINT *a) {
	(void)self, (void)d, (void)r, (void)l, (void)f, (void)p, (void)v, (void)e, (void)a;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE parent(IAccessible *self, IDispatch **out) {
	(void)self;
	return AccessibleObjectFromWindow(g_list, (DWORD)OBJID_WINDOW, &IID_IDispatch, (void **)out);
}
static HRESULT STDMETHODCALLTYPE child_count(IAccessible *self, LONG *n) {
	(void)self;
	*n = 3;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE child(IAccessible *self, VARIANT v, IDispatch **out) {
	(void)self;
	*out = NULL;
	return child_of(v) > 0 ? S_FALSE : E_INVALIDARG;
}
static HRESULT STDMETHODCALLTYPE name(IAccessible *self, VARIANT v, BSTR *out) {
	(void)self;
	LONG c = child_of(v);
	return c < 0 ? E_INVALIDARG : text(c == 4 ? L"Basket full" : c ? fruits[c - 1] : L"Fruit", out);
}
static HRESULT STDMETHODCALLTYPE value(IAccessible *self, VARIANT v, BSTR *out) {
	(void)self, (void)v;
	return text(NULL, out);
}
static HRESULT STDMETHODCALLTYPE description(IAccessible *self, VARIANT v, BSTR *out) {
	(void)self;
	return text(child_of(v) == 3 ? L"In season" : NULL, out);
}
static HRESULT STDMETHODCALLTYPE role(IAccessible *self, VARIANT v, VARIANT *out) {
	(void)self;
	LONG c = child_of(v);
	if (c < 0) {
		return E_INVALIDARG;
	}
	V_VT(out) = VT_I4, V_I4(out) = c == 4 ? ROLE_SYSTEM_ALERT : c ? ROLE_SYSTEM_LISTITEM : ROLE_SYSTEM_LIST;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE state(IAccessible *self, VARIANT v, VARIANT *out) {
	(void)self;
	LONG c = child_of(v);
	if (c < 0) {
		return E_INVALIDARG;
	}
	int focused = GetFocus() == g_list;
	LONG s = STATE_SYSTEM_FOCUSABLE;
	if (c) {
		s |= STATE_SYSTEM_SELECTABLE | (c == g_current ? STATE_SYSTEM_SELECTED | (focused ? STATE_SYSTEM_FOCUSED : 0) : 0);
	} else {
		s |= focused ? STATE_SYSTEM_FOCUSED : 0;
	}
	V_VT(out) = VT_I4, V_I4(out) = s;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE help(IAccessible *self, VARIANT v, BSTR *out) {
	(void)self, (void)v;
	return text(NULL, out);
}
static HRESULT STDMETHODCALLTYPE help_topic(IAccessible *self, BSTR *f, VARIANT v, LONG *t) {
	(void)self, (void)f, (void)v, (void)t;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE shortcut(IAccessible *self, VARIANT v, BSTR *out) {
	(void)self;
	return text(child_of(v) == 0 ? L"Alt+F" : NULL, out);
}
static HRESULT STDMETHODCALLTYPE focus(IAccessible *self, VARIANT *out) {
	(void)self;
	VariantInit(out);
	if (GetFocus() == g_list) {
		V_VT(out) = VT_I4, V_I4(out) = g_current;
	}
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE selection(IAccessible *self, VARIANT *out) {
	(void)self;
	V_VT(out) = VT_I4, V_I4(out) = g_current;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE default_action(IAccessible *self, VARIANT v, BSTR *out) {
	(void)self;
	return text(child_of(v) > 0 ? L"Choose" : NULL, out);
}
static HRESULT STDMETHODCALLTYPE take(IAccessible *self, LONG how, VARIANT v) {
	(void)self;
	LONG c = child_of(v);
	if (c < 0) {
		return E_INVALIDARG;
	}
	if (how & SELFLAG_TAKEFOCUS) {
		SetFocus(g_list);
	}
	if (c && c <= 3) {
		moved(c);
	}
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE location(IAccessible *self, LONG *x, LONG *y, LONG *w, LONG *h, VARIANT v) {
	(void)self;
	LONG c = child_of(v);
	RECT area;
	GetClientRect(g_list, &area);
	if (c > 0) {
		area.top = (c - 1) * ROW, area.bottom = c * ROW;
	}
	MapWindowPoints(g_list, NULL, (POINT *)&area, 2);
	*x = area.left, *y = area.top, *w = area.right - area.left, *h = area.bottom - area.top;
	return c < 0 ? E_INVALIDARG : S_OK;
}
static HRESULT STDMETHODCALLTYPE navigate(IAccessible *self, LONG d, VARIANT s, VARIANT *out) {
	(void)self, (void)d, (void)s, (void)out;
	return E_NOTIMPL;
}
static HRESULT STDMETHODCALLTYPE hit(IAccessible *self, LONG x, LONG y, VARIANT *out) {
	(void)self;
	POINT p = {x, y};
	RECT area;
	ScreenToClient(g_list, &p);
	GetClientRect(g_list, &area);
	VariantInit(out);
	if (!PtInRect(&area, p)) {
		return S_FALSE;
	}
	V_VT(out) = VT_I4, V_I4(out) = p.y / ROW < 3 ? p.y / ROW + 1 : CHILDID_SELF;
	return S_OK;
}
static HRESULT STDMETHODCALLTYPE act(IAccessible *self, VARIANT v) {
	(void)self;
	return child_of(v) > 0 ? S_OK : DISP_E_MEMBERNOTFOUND;
}
static HRESULT STDMETHODCALLTYPE put_text(IAccessible *self, VARIANT v, BSTR t) {
	(void)self, (void)v, (void)t;
	return E_NOTIMPL;
}

static IAccessibleVtbl g_table = {
	query, add_ref, release, type_info_count, type_info, ids, invoke, parent, child_count, child, name, value, description, role, state, help,
	help_topic, shortcut, focus, selection, default_action, take, location, navigate, hit, act, put_text, put_text,
};
static IAccessible g_accessible = {&g_table};

static LRESULT CALLBACK list(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_GETOBJECT:
		if ((LONG)lp == OBJID_CLIENT) {
			return LresultFromObject(&IID_IAccessible, wp, (IUnknown *)&g_accessible);
		}
		break;
	case WM_GETDLGCODE:
		return DLGC_WANTARROWS;
	case WM_SETFOCUS:
		InvalidateRect(w, NULL, TRUE);
		NotifyWinEvent(EVENT_OBJECT_FOCUS, w, OBJID_CLIENT, g_current);
		return 0;
	case WM_KEYDOWN:
		if (wp == VK_DOWN && g_current < 3) {
			moved(g_current + 1);
		} else if (wp == VK_UP && g_current > 1) {
			moved(g_current - 1);
		}
		return 0;
	case WM_LBUTTONDOWN:
		SetFocus(w);
		return 0;
	case WM_PAINT: {
		PAINTSTRUCT paint;
		HDC dc = BeginPaint(w, &paint);
		for (int i = 0; i < 3; i++) {
			RECT row = {2, i * ROW, 200, (i + 1) * ROW};
			if (i + 1 == g_current) {
				FillRect(dc, &row, (HBRUSH)(COLOR_HIGHLIGHT + 1));
			}
			DrawTextW(dc, fruits[i], -1, &row, DT_SINGLELINE | DT_VCENTER);
		}
		EndPaint(w, &paint);
		return 0;
	}
	}
	return DefWindowProcW(w, message, wp, lp);
}

static LRESULT CALLBACK form(HWND w, UINT message, WPARAM wp, LPARAM lp) {
	switch (message) {
	case WM_CREATE:
		CreateWindowExW(0, L"Static", L"&Name:", WS_CHILD | WS_VISIBLE, 10, 12, 80, 20, w, NULL, GetModuleHandleW(NULL), NULL);
		SetFocus(CreateWindowExW(0, L"Edit", L"", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 100, 10, 200, 22, w, NULL, GetModuleHandleW(NULL), NULL));
		g_status = CreateWindowExW(0, L"Static", L"", WS_CHILD | WS_VISIBLE, 10, 120, 300, 20, w, NULL, GetModuleHandleW(NULL), NULL);
		g_list = CreateWindowExW(0, L"AuriFruits", L"", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 100, 44, 200, 3 * ROW + 4, w, NULL, GetModuleHandleW(NULL), NULL);
		return 0;
	case WM_DESTROY:
		PostQuitMessage(0);
		return 0;
	}
	return DefWindowProcW(w, message, wp, lp);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, PWSTR line, int show) {
	(void)previous, (void)line;
	/* An object is handed to another process through COM. */
	OleInitialize(NULL);
	WNDCLASSW c = {0};
	c.lpfnWndProc = list;
	c.hInstance = instance;
	c.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
	c.hbrBackground = (HBRUSH)(COLOR_WINDOW + 1);
	c.lpszClassName = L"AuriFruits";
	RegisterClassW(&c);
	c.lpfnWndProc = form;
	c.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1);
	c.lpszClassName = L"AuriWineMsaa";
	RegisterClassW(&c);
	HWND w = CreateWindowExW(WS_EX_CONTROLPARENT, L"AuriWineMsaa", L"Auri Wine Own Objects", WS_OVERLAPPEDWINDOW, 100, 100, 340, 180, NULL, NULL, instance, NULL);
	ShowWindow(w, show);
	MSG m;
	while (GetMessageW(&m, NULL, 0, 0) > 0) {
		if (m.message == WM_KEYDOWN && m.wParam == VK_ESCAPE) {
			DestroyWindow(w);
			continue;
		}
		if (m.message == WM_KEYDOWN && m.wParam == VK_F2) {
			SetWindowTextW(g_status, L"3 apples picked");
			NotifyWinEvent(EVENT_OBJECT_LIVEREGIONCHANGED, g_status, OBJID_CLIENT, CHILDID_SELF);
			continue;
		}
		if (m.message == WM_KEYDOWN && m.wParam == VK_F3) {
			NotifyWinEvent(EVENT_SYSTEM_ALERT, g_list, OBJID_CLIENT, 4);
			continue;
		}
		if (!IsDialogMessageW(w, &m)) {
			TranslateMessage(&m);
			DispatchMessageW(&m);
		}
	}
	OleUninitialize();
	return 0;
}
