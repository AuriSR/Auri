/* IAccessible2 of the objects programs give of their own (browsers, and
 * the programs made with them: Chromium's, Firefox's), as NVDA reads it:
 * asked of an object's IAccessible as a service of it, it says what the
 * object is beyond what MSAA can (headings, paragraphs, landmarks, forms),
 * its states, its level and place in its group, and its attributes as the
 * page gives them ("xml-roles:navigation;tag:nav;"), which Auri reads as
 * it reads the bus's. Every object of IAccessible2 has a unique id that
 * the window's object finds it by as a child id: that id is the object's
 * identity for Auri, the same however it was come to (an event, its
 * parent, the copy of a document). */
#include "access_ia2.h"

#include <wchar.h>

IAccessible2 *ia2_of_unknown(IUnknown *unknown) {
	IServiceProvider *provider = NULL;
	IAccessible2 *a2 = NULL;
	if (!unknown) {
		return NULL;
	}
	if (SUCCEEDED(IUnknown_QueryInterface(unknown, &IID_IServiceProvider, (void **)&provider)) && provider) {
		if (FAILED(IServiceProvider_QueryService(provider, &IID_IAccessible, &IID_IAccessible2, (void **)&a2))) {
			a2 = NULL;
		}
		IServiceProvider_Release(provider);
	}
	if (!a2 && FAILED(IUnknown_QueryInterface(unknown, &IID_IAccessible2, (void **)&a2))) {
		a2 = NULL;
	}
	return a2;
}

IAccessible2 *ia2_of(IAccessible *acc) {
	return ia2_of_unknown((IUnknown *)acc);
}


int ia2_identity(IAccessible2 *a2, HWND fallback, LONG *uid, HWND *window) {
	HWND w = NULL;
	/* An id of 0 is no object's: child id 0 is the window's own. */
	if (IAccessible2_get_uniqueID(a2, uid) != S_OK || *uid == 0) {
		return 0;
	}
	/* A program that gives it above 0 finds the object by it below 0, as the browsers' are. */
	*uid = *uid < 0 ? *uid : -*uid;
	if (IAccessible2_get_windowHandle(a2, &w) != S_OK || !w || !IsWindow(w)) {
		w = fallback;
	}
	*window = w;
	return 1;
}

uint8_t ia2_role_of(LONG role, uint32_t *states) {
	if (role < 0x400) {
		return access_msaa_role(role, states);
	}
	switch (role) {
	case IA2_ROLE_HEADING: return ROLE_HEADING;
	case IA2_ROLE_PARAGRAPH: return ROLE_PARAGRAPH;
	case IA2_ROLE_SECTION:
	case IA2_ROLE_BLOCK_QUOTE:
	case IA2_ROLE_FOOTNOTE:
	case IA2_ROLE_ENDNOTE:
	case IA2_ROLE_NOTE:
	case IA2_ROLE_PAGE:
	case IA2_ROLE_HEADER:
	case IA2_ROLE_FOOTER:
	case IA2_ROLE_COMMENT:
	case IA2_ROLE_SUGGESTION:
	case IA2_ROLE_INTERNAL_FRAME:
	case IA2_ROLE_TEXT_FRAME: return ROLE_SECTION;
	case IA2_ROLE_LANDMARK:
	case IA2_ROLE_COMPLEMENTARY_CONTENT: return ROLE_LANDMARK;
	case IA2_ROLE_FORM: return ROLE_FORM;
	case IA2_ROLE_TOGGLE_BUTTON: *states |= STATE_CHECKABLE; return ROLE_TOGGLE_BUTTON;
	case IA2_ROLE_LEVEL_BAR: return ROLE_LEVEL_BAR;
	case IA2_ROLE_CONTENT_INSERTION: return ROLE_INSERTION;
	case IA2_ROLE_CONTENT_DELETION: return ROLE_DELETION;
	case IA2_ROLE_MARK: return ROLE_MARK;
	case IA2_ROLE_CHECK_MENU_ITEM: return ROLE_CHECK_MENU_ITEM;
	case IA2_ROLE_RADIO_MENU_ITEM: return ROLE_RADIO_MENU_ITEM;
	case IA2_ROLE_LABEL:
	case IA2_ROLE_CAPTION: return ROLE_LABEL;
	case IA2_ROLE_EDITBAR:
	case IA2_ROLE_DATE_EDITOR: return ROLE_ENTRY;
	case IA2_ROLE_FRAME: return ROLE_WINDOW;
	case IA2_ROLE_ICON:
	case IA2_ROLE_IMAGE_MAP: return ROLE_IMAGE;
	default: return ROLE_PANE;
	}
}

/* An attribute's value, with IAccessible2's escapes (a backslash before `\:;,=`) taken out: false when it is not there. */
int ia2_attribute(const wchar_t *all, const wchar_t *key, wchar_t *out, int room) {
	size_t length = wcslen(key);
	for (const wchar_t *at = all; at && *at;) {
		int here = wcsncmp(at, key, length) == 0 && at[length] == L':';
		const wchar_t *p = here ? at + length + 1 : at;
		int n = 0;
		while (*p && *p != L';') {
			if (*p == L'\\' && p[1]) {
				p++;
			}
			if (here && n < room - 1) {
				out[n++] = *p;
			}
			p++;
		}
		if (here) {
			out[n] = 0;
			return 1;
		}
		at = *p ? p + 1 : p;
	}
	return 0;
}

void ia2_read(IAccessible2 *a2, access_snapshot *s) {
	LONG role = 0, level = 0, similar = 0, position = 0;
	AccessibleStates states = 0;
	BSTR attributes = NULL;
	/* A role of MSAA's it repeats is read as MSAA's was (a protected text is a password). */
	if (a2->lpVtbl->role(a2, &role) == S_OK && role >= 0x400) {
		s->role = ia2_role_of(role, &s->states);
	}
	if (IAccessible2_get_states(a2, &states) == S_OK) {
		s->states |= (states & IA2_STATE_EDITABLE ? STATE_EDITABLE : 0) | (states & IA2_STATE_MULTI_LINE ? STATE_MULTI_LINE : 0) |
			(states & IA2_STATE_REQUIRED ? STATE_REQUIRED : 0) | (states & IA2_STATE_INVALID_ENTRY ? STATE_INVALID : 0) |
			(states & IA2_STATE_CHECKABLE ? STATE_CHECKABLE : 0);
	}
	if (IAccessible2_get_attributes(a2, &attributes) == S_OK && attributes) {
		wcsncpy(s->attributes, attributes, ACCESS_TEXT - 1);
		s->attributes[ACCESS_TEXT - 1] = 0;
	}
	SysFreeString(attributes);
	wchar_t value[16];
	if (ia2_attribute(s->attributes, L"level", value, ARRAYSIZE(value))) {
		s->level = (uint16_t)wcstoul(value, NULL, 10);
	}
	if (IAccessible2_get_groupPosition(a2, &level, &similar, &position) == S_OK) {
		if (!s->level && level > 0 && s->role != ROLE_HEADING) {
			s->level = (uint16_t)level;
		}
		if (similar > 0 && position > 0) {
			s->position = (uint32_t)position, s->count = (uint32_t)similar;
		}
	}
}
