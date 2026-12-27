/*
 * The text pattern of e2e/fixtures/wine_uia.c's field, as Qt's and WPF's
 * fields have it: its text, its selection from the anchor to the caret
 * (Left and Right move the caret, with Shift the anchor stays), and its
 * caret put where a range is selected. Ranges are places in the text,
 * in UTF-16 units; a character is a unit.
 */
#define COBJMACROS
#include <windows.h>
#include <ole2.h>
#include <uiautomation.h>

#include <stdlib.h>
#include <wchar.h>

/* wine_uia.c */
extern wchar_t g_name[64];
extern int g_caret, g_anchor;
IRawElementProviderSimple *field_element(void);
void caret_moved(void);

typedef struct {
	ITextRangeProvider iface;
	LONG refs;
	int start, end;
} range;

#define RANGE(p) ((range *)(p))

static ITextRangeProvider *range_of(int start, int end);

static int length(void) {
	return (int)wcslen(g_name);
}

static int clamp(int at) {
	return at < 0 ? 0 : at > length() ? length() : at;
}

static HRESULT STDMETHODCALLTYPE r_query(ITextRangeProvider *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_ITextRangeProvider) || IsEqualIID(iid, &IID_IUnknown)) {
		*out = self;
		ITextRangeProvider_AddRef(self);
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static ULONG STDMETHODCALLTYPE r_add(ITextRangeProvider *self) {
	return (ULONG)InterlockedIncrement(&RANGE(self)->refs);
}

static ULONG STDMETHODCALLTYPE r_release(ITextRangeProvider *self) {
	LONG refs = InterlockedDecrement(&RANGE(self)->refs);
	if (!refs) {
		free(self);
	}
	return (ULONG)refs;
}

static HRESULT STDMETHODCALLTYPE r_clone(ITextRangeProvider *self, ITextRangeProvider **out) {
	*out = range_of(RANGE(self)->start, RANGE(self)->end);
	return *out ? S_OK : E_OUTOFMEMORY;
}

static HRESULT STDMETHODCALLTYPE r_compare(ITextRangeProvider *self, ITextRangeProvider *other, BOOL *out) {
	*out = other && RANGE(self)->start == RANGE(other)->start && RANGE(self)->end == RANGE(other)->end;
	return S_OK;
}

static int *end_of(ITextRangeProvider *r, enum TextPatternRangeEndpoint which) {
	return which == TextPatternRangeEndpoint_Start ? &RANGE(r)->start : &RANGE(r)->end;
}

static HRESULT STDMETHODCALLTYPE r_compare_ends(ITextRangeProvider *self, enum TextPatternRangeEndpoint which, ITextRangeProvider *other,
	enum TextPatternRangeEndpoint others, int *out) {
	*out = *end_of(self, which) - *end_of(other, others);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_expand(ITextRangeProvider *self, enum TextUnit unit) {
	if (unit == TextUnit_Character) {
		RANGE(self)->end = clamp(RANGE(self)->start + 1);
	} else {
		RANGE(self)->start = 0, RANGE(self)->end = length();
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_find_attribute(ITextRangeProvider *self, TEXTATTRIBUTEID id, VARIANT value, BOOL backward, ITextRangeProvider **out) {
	(void)self, (void)id, (void)value, (void)backward;
	*out = NULL;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_find_text(ITextRangeProvider *self, BSTR text, BOOL backward, BOOL ignore_case, ITextRangeProvider **out) {
	(void)self, (void)text, (void)backward, (void)ignore_case;
	*out = NULL;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_attribute(ITextRangeProvider *self, TEXTATTRIBUTEID id, VARIANT *out) {
	IUnknown *none = NULL;
	(void)self, (void)id;
	VariantInit(out);
	if (SUCCEEDED(UiaGetReservedNotSupportedValue(&none)) && none) {
		V_VT(out) = VT_UNKNOWN, V_UNKNOWN(out) = none;
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_rects(ITextRangeProvider *self, SAFEARRAY **out) {
	(void)self;
	*out = SafeArrayCreateVector(VT_R8, 0, 0);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_element(ITextRangeProvider *self, IRawElementProviderSimple **out) {
	(void)self;
	*out = field_element();
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_text(ITextRangeProvider *self, int most, BSTR *out) {
	int start = clamp(RANGE(self)->start), end = clamp(RANGE(self)->end), n = end > start ? end - start : 0;
	n = most >= 0 && most < n ? most : n;
	*out = SysAllocStringLen(g_name + start, (UINT)n);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_move(ITextRangeProvider *self, enum TextUnit unit, int count, int *moved) {
	(void)unit;
	int at = clamp(RANGE(self)->start + count);
	*moved = at - RANGE(self)->start;
	RANGE(self)->start = RANGE(self)->end = at;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_move_end(ITextRangeProvider *self, enum TextPatternRangeEndpoint which, enum TextUnit unit, int count, int *moved) {
	(void)unit;
	int *end = end_of(self, which), at = clamp(*end + count);
	*moved = at - *end;
	*end = at;
	RANGE(self)->end = RANGE(self)->end < RANGE(self)->start ? RANGE(self)->start : RANGE(self)->end;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_move_by_range(ITextRangeProvider *self, enum TextPatternRangeEndpoint which, ITextRangeProvider *other,
	enum TextPatternRangeEndpoint others) {
	*end_of(self, which) = *end_of(other, others);
	if (RANGE(self)->end < RANGE(self)->start) {
		*end_of(self, which == TextPatternRangeEndpoint_Start ? TextPatternRangeEndpoint_End : TextPatternRangeEndpoint_Start) = *end_of(self, which);
	}
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_select(ITextRangeProvider *self) {
	g_anchor = clamp(RANGE(self)->start), g_caret = clamp(RANGE(self)->end);
	caret_moved();
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_nothing(ITextRangeProvider *self) {
	(void)self;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_scroll(ITextRangeProvider *self, BOOL top) {
	(void)self, (void)top;
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE r_children(ITextRangeProvider *self, SAFEARRAY **out) {
	(void)self;
	*out = SafeArrayCreateVector(VT_UNKNOWN, 0, 0);
	return S_OK;
}

static ITextRangeProviderVtbl range_vtbl = {
	.QueryInterface = r_query,
	.AddRef = r_add,
	.Release = r_release,
	.Clone = r_clone,
	.Compare = r_compare,
	.CompareEndpoints = r_compare_ends,
	.ExpandToEnclosingUnit = r_expand,
	.FindAttribute = r_find_attribute,
	.FindText = r_find_text,
	.GetAttributeValue = r_attribute,
	.GetBoundingRectangles = r_rects,
	.GetEnclosingElement = r_element,
	.GetText = r_text,
	.Move = r_move,
	.MoveEndpointByUnit = r_move_end,
	.MoveEndpointByRange = r_move_by_range,
	.Select = r_select,
	.AddToSelection = r_nothing,
	.RemoveFromSelection = r_nothing,
	.ScrollIntoView = r_scroll,
	.GetChildren = r_children,
};

static ITextRangeProvider *range_of(int start, int end) {
	range *r = calloc(1, sizeof(*r));
	if (!r) {
		return NULL;
	}
	r->iface.lpVtbl = &range_vtbl, r->refs = 1, r->start = start, r->end = end;
	return &r->iface;
}

static HRESULT STDMETHODCALLTYPE t_query(ITextProvider *self, REFIID iid, void **out) {
	if (IsEqualIID(iid, &IID_ITextProvider) || IsEqualIID(iid, &IID_IUnknown)) {
		*out = self;
		return S_OK;
	}
	*out = NULL;
	return E_NOINTERFACE;
}

static ULONG STDMETHODCALLTYPE t_one(ITextProvider *self) {
	(void)self;
	return 1;
}

static HRESULT STDMETHODCALLTYPE t_selection(ITextProvider *self, SAFEARRAY **out) {
	(void)self;
	ITextRangeProvider *r = range_of(g_anchor < g_caret ? g_anchor : g_caret, g_anchor < g_caret ? g_caret : g_anchor);
	LONG at = 0;
	*out = SafeArrayCreateVector(VT_UNKNOWN, 0, 1);
	SafeArrayPutElement(*out, &at, r);
	ITextRangeProvider_Release(r);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE t_visible(ITextProvider *self, SAFEARRAY **out) {
	return t_selection(self, out);
}

static HRESULT STDMETHODCALLTYPE t_from_child(ITextProvider *self, IRawElementProviderSimple *child, ITextRangeProvider **out) {
	(void)self, (void)child;
	*out = NULL;
	return E_INVALIDARG;
}

static HRESULT STDMETHODCALLTYPE t_from_point(ITextProvider *self, struct UiaPoint point, ITextRangeProvider **out) {
	(void)self, (void)point;
	*out = range_of(g_caret, g_caret);
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE t_document(ITextProvider *self, ITextRangeProvider **out) {
	(void)self;
	*out = range_of(0, length());
	return S_OK;
}

static HRESULT STDMETHODCALLTYPE t_kind(ITextProvider *self, enum SupportedTextSelection *out) {
	(void)self;
	*out = SupportedTextSelection_Single;
	return S_OK;
}

static ITextProviderVtbl text_vtbl = {
	.QueryInterface = t_query,
	.AddRef = t_one,
	.Release = t_one,
	.GetSelection = t_selection,
	.GetVisibleRanges = t_visible,
	.RangeFromChild = t_from_child,
	.RangeFromPoint = t_from_point,
	.get_DocumentRange = t_document,
	.get_SupportedTextSelection = t_kind,
};
static ITextProvider g_text = {&text_vtbl};

IUnknown *field_text(void) {
	return (IUnknown *)&g_text;
}
