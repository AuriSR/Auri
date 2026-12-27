/* What an element of UI Automation's is, in MSAA's terms, as Windows' UI
 * Automation gives it to MSAA's clients: its role that of its control type,
 * its states those of its properties and patterns, its value the Value
 * pattern's (or the RangeValue's), its default action the first of Invoke,
 * Toggle, ExpandCollapse and SelectionItem it has (access_uia.c gives these
 * as an object's). What it is is read of its properties, its patterns'
 * too: Wine's UI Automation has no pattern's own getters, and gives a
 * property only as it is, without UI Automation's default for one an
 * element does not have: none is taken for false, or for nothing. What
 * Wine cannot give, the program itself is asked (access_uia_ask.c). */
#define COBJMACROS
#include "access.h"
#include "access_uia.h"

#include <stdio.h>

int access_uia_property(IUIAutomationElement *e, PROPERTYID id, VARIANT *out) {
	VariantInit(out);
	if (FAILED(IUIAutomationElement_GetCurrentPropertyValueEx(e, id, TRUE, out))) {
		VariantInit(out);
		return 0;
	}
	/* What it does not have is told as UI Automation's own object for that. */
	if (V_VT(out) == VT_EMPTY || V_VT(out) == VT_UNKNOWN) {
		VariantClear(out);
		return 0;
	}
	return 1;
}

int access_uia_bool(IUIAutomationElement *e, PROPERTYID id, int otherwise) {
	VARIANT v;
	if (!access_uia_property(e, id, &v)) {
		return otherwise;
	}
	int yes = V_VT(&v) == VT_BOOL ? V_BOOL(&v) != VARIANT_FALSE : otherwise;
	VariantClear(&v);
	return yes;
}

BSTR access_uia_text(IUIAutomationElement *e, PROPERTYID id) {
	VARIANT v;
	if (!access_uia_property(e, id, &v)) {
		return NULL;
	}
	if (V_VT(&v) != VT_BSTR || !V_BSTR(&v) || !V_BSTR(&v)[0]) {
		VariantClear(&v);
		return NULL;
	}
	return V_BSTR(&v);
}

SAFEARRAY *access_uia_runtime_id(IUIAutomationElement *e) {
	VARIANT v;
	if (!access_uia_property(e, UIA_RuntimeIdPropertyId, &v)) {
		return NULL;
	}
	if (V_VT(&v) != (VT_ARRAY | VT_I4)) {
		VariantClear(&v);
		return NULL;
	}
	return V_ARRAY(&v);
}

/* The first number of the runtime id of a window's element, and of its elements: the window is the second. */
#define WINDOW_ID 42

/* The numbers of a runtime id, and how many. */
LONG access_uia_id_numbers(SAFEARRAY *id, int **numbers) {
	LONG low = 0, high = -1;
	*numbers = NULL;
	if (!id || FAILED(SafeArrayGetLBound(id, 1, &low)) || FAILED(SafeArrayGetUBound(id, 1, &high)) || FAILED(SafeArrayAccessData(id, (void **)numbers))) {
		return 0;
	}
	return high - low + 1;
}

/* The window an element's own runtime id names (UI Automation's ids of a window's elements begin with it). */
static HWND window_in_id(IUIAutomationElement *e) {
	SAFEARRAY *id = access_uia_runtime_id(e);
	int *numbers;
	LONG n = access_uia_id_numbers(id, &numbers);
	HWND w = n >= 2 && numbers[0] == WINDOW_ID ? (HWND)(LONG_PTR)(unsigned)numbers[1] : NULL;
	if (numbers) {
		SafeArrayUnaccessData(id);
	}
	if (id) {
		SafeArrayDestroy(id);
	}
	return w && IsWindow(w) ? w : NULL;
}

HWND access_uia_window_of(IUIAutomationElement *e) {
	return e ? window_in_id(e) : NULL;
}

void *access_uia_pattern(IUIAutomationElement *e, PATTERNID id, REFIID iid) {
	IUnknown *p = NULL;
	void *out = NULL;
	if (SUCCEEDED(IUIAutomationElement_GetCurrentPattern(e, id, &p)) && p) {
		IUnknown_QueryInterface(p, iid, &out);
		IUnknown_Release(p);
	}
	return out;
}

LONG access_uia_role(IUIAutomationElement *e) {
	static const struct {
		CONTROLTYPEID type;
		LONG role;
	} roles[] = {
		{UIA_ButtonControlTypeId, ROLE_SYSTEM_PUSHBUTTON},
		{UIA_CheckBoxControlTypeId, ROLE_SYSTEM_CHECKBUTTON},
		{UIA_ComboBoxControlTypeId, ROLE_SYSTEM_COMBOBOX},
		{UIA_EditControlTypeId, ROLE_SYSTEM_TEXT},
		{UIA_HyperlinkControlTypeId, ROLE_SYSTEM_LINK},
		{UIA_ImageControlTypeId, ROLE_SYSTEM_GRAPHIC},
		{UIA_ListItemControlTypeId, ROLE_SYSTEM_LISTITEM},
		{UIA_ListControlTypeId, ROLE_SYSTEM_LIST},
		{UIA_MenuControlTypeId, ROLE_SYSTEM_MENUPOPUP},
		{UIA_MenuBarControlTypeId, ROLE_SYSTEM_MENUBAR},
		{UIA_MenuItemControlTypeId, ROLE_SYSTEM_MENUITEM},
		{UIA_ProgressBarControlTypeId, ROLE_SYSTEM_PROGRESSBAR},
		{UIA_RadioButtonControlTypeId, ROLE_SYSTEM_RADIOBUTTON},
		{UIA_ScrollBarControlTypeId, ROLE_SYSTEM_SCROLLBAR},
		{UIA_SliderControlTypeId, ROLE_SYSTEM_SLIDER},
		{UIA_SpinnerControlTypeId, ROLE_SYSTEM_SPINBUTTON},
		{UIA_StatusBarControlTypeId, ROLE_SYSTEM_STATUSBAR},
		{UIA_TabControlTypeId, ROLE_SYSTEM_PAGETABLIST},
		{UIA_TabItemControlTypeId, ROLE_SYSTEM_PAGETAB},
		{UIA_TextControlTypeId, ROLE_SYSTEM_STATICTEXT},
		{UIA_ToolBarControlTypeId, ROLE_SYSTEM_TOOLBAR},
		{UIA_ToolTipControlTypeId, ROLE_SYSTEM_TOOLTIP},
		{UIA_TreeControlTypeId, ROLE_SYSTEM_OUTLINE},
		{UIA_TreeItemControlTypeId, ROLE_SYSTEM_OUTLINEITEM},
		{UIA_CustomControlTypeId, ROLE_SYSTEM_CLIENT},
		{UIA_GroupControlTypeId, ROLE_SYSTEM_GROUPING},
		{UIA_ThumbControlTypeId, ROLE_SYSTEM_INDICATOR},
		{UIA_DataGridControlTypeId, ROLE_SYSTEM_TABLE},
		{UIA_DataItemControlTypeId, ROLE_SYSTEM_LISTITEM},
		{UIA_DocumentControlTypeId, ROLE_SYSTEM_DOCUMENT},
		{UIA_SplitButtonControlTypeId, ROLE_SYSTEM_SPLITBUTTON},
		{UIA_WindowControlTypeId, ROLE_SYSTEM_WINDOW},
		{UIA_PaneControlTypeId, ROLE_SYSTEM_PANE},
		{UIA_HeaderControlTypeId, ROLE_SYSTEM_LIST},
		{UIA_HeaderItemControlTypeId, ROLE_SYSTEM_COLUMNHEADER},
		{UIA_TableControlTypeId, ROLE_SYSTEM_TABLE},
		{UIA_TitleBarControlTypeId, ROLE_SYSTEM_TITLEBAR},
		{UIA_SeparatorControlTypeId, ROLE_SYSTEM_SEPARATOR},
		{UIA_SemanticZoomControlTypeId, ROLE_SYSTEM_LIST},
		{UIA_AppBarControlTypeId, ROLE_SYSTEM_TOOLBAR},
	};
	CONTROLTYPEID type = 0;
	if (FAILED(IUIAutomationElement_get_CurrentControlType(e, &type))) {
		type = 0;
	}
	for (size_t i = 0; i < ARRAYSIZE(roles); i++) {
		if (roles[i].type == type) {
			return roles[i].role;
		}
	}
	return ROLE_SYSTEM_CLIENT;
}

/* A number it has, or `otherwise`. */
static LONG number(IUIAutomationElement *e, PROPERTYID id, LONG otherwise) {
	VARIANT v;
	if (!access_uia_property(e, id, &v)) {
		return otherwise;
	}
	LONG n = V_VT(&v) == VT_I4 ? V_I4(&v) : otherwise;
	VariantClear(&v);
	return n;
}

/* The states of the patterns it has: checked, expanded or collapsed, selected, read only. */
static LONG pattern_states(IUIAutomationElement *e) {
	LONG s = 0;
	LONG toggled = number(e, UIA_ToggleToggleStatePropertyId, -1);
	s |= toggled == ToggleState_On ? STATE_SYSTEM_CHECKED : toggled == ToggleState_Indeterminate ? STATE_SYSTEM_MIXED : 0;
	LONG expanded = number(e, UIA_ExpandCollapseExpandCollapseStatePropertyId, ExpandCollapseState_LeafNode);
	if (expanded == ExpandCollapseState_Expanded || expanded == ExpandCollapseState_PartiallyExpanded) {
		s |= STATE_SYSTEM_EXPANDED;
	} else if (expanded == ExpandCollapseState_Collapsed) {
		s |= STATE_SYSTEM_COLLAPSED;
	}
	VARIANT selected;
	if (access_uia_property(e, UIA_SelectionItemIsSelectedPropertyId, &selected)) {
		s |= STATE_SYSTEM_SELECTABLE | (V_VT(&selected) == VT_BOOL && V_BOOL(&selected) ? STATE_SYSTEM_SELECTED : 0);
		VariantClear(&selected);
	}
	s |= access_uia_bool(e, UIA_ValueIsReadOnlyPropertyId, 0) ? STATE_SYSTEM_READONLY : 0;
	return s;
}

LONG access_uia_state(IUIAutomationElement *e) {
	LONG s = pattern_states(e);
	/* One that does not say whether it is enabled is taken to be. */
	s |= !access_uia_bool(e, UIA_IsEnabledPropertyId, 1) ? STATE_SYSTEM_UNAVAILABLE : 0;
	s |= access_uia_bool(e, UIA_IsKeyboardFocusablePropertyId, 0) ? STATE_SYSTEM_FOCUSABLE : 0;
	s |= access_uia_bool(e, UIA_HasKeyboardFocusPropertyId, 0) ? STATE_SYSTEM_FOCUSED : 0;
	s |= access_uia_bool(e, UIA_IsOffscreenPropertyId, 0) ? STATE_SYSTEM_OFFSCREEN : 0;
	s |= access_uia_bool(e, UIA_IsPasswordPropertyId, 0) ? STATE_SYSTEM_PROTECTED : 0;
	return s;
}

HRESULT access_uia_value(IUIAutomationElement *e, BSTR *out) {
	*out = access_uia_text(e, UIA_ValueValuePropertyId);
	if (*out) {
		return S_OK;
	}
	VARIANT v;
	if (!access_uia_property(e, UIA_RangeValueValuePropertyId, &v)) {
		return S_FALSE;
	}
	HRESULT got = V_VT(&v) == VT_R8 ? S_OK : S_FALSE;
	if (got == S_OK) {
		wchar_t text[32];
		_snwprintf(text, ARRAYSIZE(text), L"%g", V_R8(&v));
		text[ARRAYSIZE(text) - 1] = 0;
		*out = SysAllocString(text);
	}
	VariantClear(&v);
	return got;
}

HRESULT access_uia_act(IUIAutomationElement *e) {
	IUIAutomationInvokePattern *i = access_uia_pattern(e, UIA_InvokePatternId, &IID_IUIAutomationInvokePattern);
	if (i) {
		HRESULT hr = IUIAutomationInvokePattern_Invoke(i);
		IUIAutomationInvokePattern_Release(i);
		return hr;
	}
	IUIAutomationTogglePattern *t = access_uia_pattern(e, UIA_TogglePatternId, &IID_IUIAutomationTogglePattern);
	if (t) {
		HRESULT hr = IUIAutomationTogglePattern_Toggle(t);
		IUIAutomationTogglePattern_Release(t);
		return hr;
	}
	IUIAutomationExpandCollapsePattern *x = access_uia_pattern(e, UIA_ExpandCollapsePatternId, &IID_IUIAutomationExpandCollapsePattern);
	if (x) {
		enum ExpandCollapseState now = ExpandCollapseState_LeafNode;
		IUIAutomationExpandCollapsePattern_get_CurrentExpandCollapseState(x, &now);
		HRESULT hr = now == ExpandCollapseState_Expanded ? IUIAutomationExpandCollapsePattern_Collapse(x) : IUIAutomationExpandCollapsePattern_Expand(x);
		IUIAutomationExpandCollapsePattern_Release(x);
		return hr;
	}
	IUIAutomationSelectionItemPattern *p = access_uia_pattern(e, UIA_SelectionItemPatternId, &IID_IUIAutomationSelectionItemPattern);
	if (p) {
		HRESULT hr = IUIAutomationSelectionItemPattern_Select(p);
		IUIAutomationSelectionItemPattern_Release(p);
		return hr;
	}
	return DISP_E_MEMBERNOTFOUND;
}
