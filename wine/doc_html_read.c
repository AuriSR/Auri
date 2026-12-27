/* What an element of a page of MSHTML's is (doc_walk_html.c copies the
 * page): whether it shows, whether it is an object of its own or only
 * marks words, and as an object its role, states, name, value and where it
 * leads, as a browser makes it accessible. */
#include "doc_html.h"

#include <stdio.h>
#include <string.h>
#include <wchar.h>

/* The value of the field described last, as it is (its name and value fields have it in a line, and shorter). */
static wchar_t g_field_text[DOC_MOST_TEXT + 1];

static void keep_field_text(const wchar_t *value) {
	g_field_text[0] = 0;
	if (value) {
		wcsncpy(g_field_text, value, DOC_MOST_TEXT);
		g_field_text[DOC_MOST_TEXT] = 0;
	}
}

const wchar_t *html_field_text(void) {
	return g_field_text;
}

int doc_is_html(HWND w) {
	wchar_t name[32];
	return GetClassNameW(w, name, ARRAYSIZE(name)) && !wcscmp(name, L"Internet Explorer_Server");
}

static int committed(const void *at) {
	MEMORY_BASIC_INFORMATION m;
	return at && VirtualQuery(at, &m, sizeof(m)) && m.State == MEM_COMMIT && !(m.Protect & (PAGE_NOACCESS | PAGE_GUARD));
}

IHTMLDocument2 *doc_html_document(HWND w) {
	/* Wine's MSHTML keeps its document object on the window it shows it in: asked only when its table of methods is
	 * there to be called. */
	IUnknown *object = doc_is_html(w) ? GetPropW(w, L"THIS") : NULL;
	void **methods = committed(object) ? *(void ***)object : NULL;
	IHTMLDocument2 *d = NULL;
	if (!committed(methods) || !committed(methods[0]) || FAILED(IUnknown_QueryInterface(object, &IID_IHTMLDocument2, (void **)&d))) {
		return NULL;
	}
	return d;
}

/* Its attribute as text, or NULL when it has none. */
static BSTR attribute(IHTMLElement *e, const wchar_t *name) {
	BSTR n = SysAllocString(name), found = NULL;
	VARIANT v;
	VariantInit(&v);
	if (n && SUCCEEDED(IHTMLElement_getAttribute(e, n, 0, &v)) && V_VT(&v) == VT_BSTR) {
		found = V_BSTR(&v);
		V_VT(&v) = VT_EMPTY;
	}
	VariantClear(&v);
	SysFreeString(n);
	return found;
}

/* `text` as the page shows it: white space run together and taken off both ends. */
static void shown(const wchar_t *text, wchar_t *out, int room) {
	int n = 0, space = 0;
	for (; text && *text && n < room - 1; text++) {
		if (*text == ' ' || *text == '\t' || *text == '\n' || *text == '\r' || *text == '\f') {
			space = n > 0;
		} else {
			if (space && n < room - 2) {
				out[n++] = ' ';
			}
			space = 0;
			out[n++] = *text;
		}
	}
	out[n] = 0;
}

static void set(wchar_t *field, const wchar_t *text) {
	if (text && !field[0]) {
		shown(text, field, ACCESS_TEXT);
	}
}

void html_inner_text(IHTMLElement *e, wchar_t *field) {
	BSTR text = NULL;
	if (!field[0] && SUCCEEDED(IHTMLElement_get_innerText(e, &text))) {
		set(field, text);
	}
	SysFreeString(text);
}

/* Whether it shows; whether it is a block (a paragraph is, a link is not), as its style has it. */
static int shows(IHTMLElement *e, int *block) {
	IHTMLElement2 *e2 = NULL;
	IHTMLCurrentStyle *style = NULL;
	BSTR v = NULL;
	int showing = 1;
	if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLElement2, (void **)&e2)) && e2) {
		if (SUCCEEDED(IHTMLElement2_get_currentStyle(e2, &style)) && style) {
			if (SUCCEEDED(IHTMLCurrentStyle_get_display(style, &v)) && v) {
				showing = wcscmp(v, L"none") != 0;
				*block = wcsncmp(v, L"inline", 6) != 0;
			}
			SysFreeString(v);
			v = NULL;
			if (showing && SUCCEEDED(IHTMLCurrentStyle_get_visibility(style, &v)) && v && !wcscmp(v, L"hidden")) {
				showing = 0;
			}
			SysFreeString(v);
			IHTMLCurrentStyle_Release(style);
		}
		IHTMLElement2_Release(e2);
	}
	return showing;
}

static int listed(const wchar_t *tag, const wchar_t *const *tags) {
	for (; *tags; tags++) {
		if (!_wcsicmp(tag, *tags)) {
			return 1;
		}
	}
	return 0;
}

static const wchar_t *const SKIPPED[] = {L"SCRIPT", L"STYLE", L"HEAD", L"TITLE", L"META", L"LINK", L"NOSCRIPT", L"TEMPLATE", L"OPTION", L"OPTGROUP", L"PARAM",
	L"AREA", L"MAP", L"LEGEND", L"CAPTION", L"COL", L"COLGROUP", L"BASE", L"OBJECT", L"EMBED", L"APPLET", NULL};
static const wchar_t *const OBJECTS[] = {L"P", L"H1", L"H2", L"H3", L"H4", L"H5", L"H6", L"DIV", L"UL", L"OL", L"MENU", L"DIR", L"LI", L"DL", L"DT", L"DD",
	L"TABLE", L"TR", L"TD", L"TH", L"IMG", L"INPUT", L"BUTTON", L"SELECT", L"TEXTAREA", L"HR", L"FORM", L"NAV", L"MAIN", L"ASIDE", L"FIELDSET",
	L"BLOCKQUOTE", L"PRE", L"SECTION", L"ARTICLE", L"HEADER", L"FOOTER", L"ADDRESS", L"FIGURE", L"FIGCAPTION", L"IFRAME", L"FRAME", L"INS", L"DEL", L"MARK",
	L"CENTER", L"DETAILS", L"SUMMARY", NULL};

void html_tag(IHTMLElement *e, wchar_t *out, int room) {
	BSTR tag = NULL;
	out[0] = 0;
	if (SUCCEEDED(IHTMLElement_get_tagName(e, &tag)) && tag) {
		wcsncpy(out, tag, (size_t)room - 1);
		out[room - 1] = 0;
	}
	SysFreeString(tag);
}

int html_kind(IHTMLElement *e, const wchar_t *tag, int *block) {
	*block = 0;
	if (!tag[0] || listed(tag, SKIPPED) || !shows(e, block)) {
		return HTML_SKIP;
	}
	BSTR v = NULL;
	int kind = HTML_OBJECT;
	if (!_wcsicmp(tag, L"BR")) {
		kind = HTML_BREAK;
	} else if (!_wcsicmp(tag, L"INPUT")) {
		kind = (v = attribute(e, L"type")) && !_wcsicmp(v, L"hidden") ? HTML_SKIP : HTML_OBJECT;
	} else if (!_wcsicmp(tag, L"IMG")) {
		/* An image whose text is none is only drawn. */
		kind = (v = attribute(e, L"alt")) && !v[0] ? HTML_SKIP : HTML_OBJECT;
	} else if (!_wcsicmp(tag, L"A")) {
		kind = (v = attribute(e, L"href")) && v[0] ? HTML_OBJECT : HTML_INLINE;
	} else if (!_wcsicmp(tag, L"THEAD") || !_wcsicmp(tag, L"TBODY") || !_wcsicmp(tag, L"TFOOT") || !_wcsicmp(tag, L"FRAMESET")) {
		kind = HTML_PASSED_THROUGH;
	} else if (!listed(tag, OBJECTS)) {
		kind = (v = attribute(e, L"role")) && v[0] ? HTML_OBJECT : *block ? HTML_OBJECT : HTML_INLINE;
	}
	SysFreeString(v);
	return kind;
}

/* An attribute of IAccessible2's added to what it says, its value's ; : and \ escaped as IAccessible2 has them. */
static void add_attribute(access_snapshot *s, const wchar_t *key, const wchar_t *value) {
	size_t n = wcslen(s->attributes);
	n += (size_t)_snwprintf(s->attributes + n, ACCESS_TEXT - 1 - n, L"%ls:", key);
	for (; value && *value && n + 3 < ACCESS_TEXT; value++) {
		if (*value == ';' || *value == ':' || *value == '\\' || *value == ',') {
			s->attributes[n++] = '\\';
		}
		s->attributes[n++] = *value;
	}
	if (n + 1 < ACCESS_TEXT) {
		s->attributes[n++] = ';';
	}
	s->attributes[n] = 0;
}

/* Whether an attribute is set: MSHTML gives one it knows as a property (`disabled`) as true or false. */
static int is_set(IHTMLElement *e, const wchar_t *name) {
	BSTR n = SysAllocString(name);
	VARIANT v;
	VariantInit(&v);
	int set_to = 0;
	if (n && SUCCEEDED(IHTMLElement_getAttribute(e, n, 0, &v))) {
		set_to = V_VT(&v) == VT_BOOL ? V_BOOL(&v) != VARIANT_FALSE : V_VT(&v) == VT_BSTR && V_BSTR(&v) && _wcsicmp(V_BSTR(&v), L"false") != 0;
	}
	VariantClear(&v);
	SysFreeString(n);
	return set_to;
}

/* A field of a form: its kind, states, value; whether its text is its value. */
static int describe_input(IHTMLElement *e, access_snapshot *s) {
	IHTMLInputElement *in = NULL;
	BSTR type = NULL, value = NULL;
	VARIANT_BOOL on = VARIANT_FALSE;
	int how = HTML_LEAF;
	if (FAILED(IHTMLElement_QueryInterface(e, &IID_IHTMLInputElement, (void **)&in)) || !in) {
		return how;
	}
	IHTMLInputElement_get_type(in, &type);
	IHTMLInputElement_get_value(in, &value);
	const wchar_t *t = type ? type : L"text";
	s->states = STATE_FOCUSABLE;
	if (!_wcsicmp(t, L"checkbox") || !_wcsicmp(t, L"radio")) {
		s->role = !_wcsicmp(t, L"radio") ? ROLE_RADIO_BUTTON : ROLE_CHECK_BOX;
		s->states |= STATE_CHECKABLE | (SUCCEEDED(IHTMLInputElement_get_checked(in, &on)) && on ? STATE_CHECKED : 0);
	} else if (!_wcsicmp(t, L"submit") || !_wcsicmp(t, L"reset") || !_wcsicmp(t, L"button") || !_wcsicmp(t, L"image") || !_wcsicmp(t, L"file")) {
		s->role = ROLE_BUTTON;
		BSTR alt = !_wcsicmp(t, L"image") ? attribute(e, L"alt") : NULL;
		set(s->name, alt ? alt : value);
		set(s->name, !_wcsicmp(t, L"reset") ? L"Reset" : !_wcsicmp(t, L"submit") ? L"Submit" : NULL);
		SysFreeString(alt);
	} else if (!_wcsicmp(t, L"range")) {
		s->role = ROLE_SLIDER;
		set(s->value, value);
	} else {
		s->role = !_wcsicmp(t, L"password") ? ROLE_PASSWORD_ENTRY : ROLE_ENTRY;
		s->states |= SUCCEEDED(IHTMLInputElement_get_readOnly(in, &on)) && on ? STATE_READ_ONLY : STATE_EDITABLE;
		if (s->role == ROLE_ENTRY) {
			set(s->value, value);
			keep_field_text(value);
			how |= HTML_VALUE_TEXT;
		}
		add_attribute(s, L"text-input-type", t);
		BSTR placeholder = attribute(e, L"placeholder");
		if (placeholder && placeholder[0]) {
			add_attribute(s, L"placeholder", placeholder);
		}
		SysFreeString(placeholder);
	}
	SysFreeString(type);
	SysFreeString(value);
	IHTMLInputElement_Release(in);
	return how;
}

/* A drop-down list, or a list box (several chosen, or several shown): its choice. */
static void describe_select(IHTMLElement *e, access_snapshot *s) {
	IHTMLSelectElement *list = NULL;
	s->role = ROLE_COMBO_BOX, s->states = STATE_FOCUSABLE;
	if (FAILED(IHTMLElement_QueryInterface(e, &IID_IHTMLSelectElement, (void **)&list)) || !list) {
		return;
	}
	VARIANT_BOOL several = VARIANT_FALSE;
	long size = 0, chosen = -1;
	IHTMLSelectElement_get_multiple(list, &several);
	IHTMLSelectElement_get_size(list, &size);
	if (several || size > 1) {
		s->role = ROLE_LIST;
		s->states |= several ? STATE_MULTI_SELECTABLE : 0;
	}
	IDispatch *item = NULL;
	IHTMLOptionElement *option = NULL;
	VARIANT at, none;
	VariantInit(&at), VariantInit(&none);
	if (SUCCEEDED(IHTMLSelectElement_get_selectedIndex(list, &chosen)) && chosen >= 0) {
		V_VT(&at) = VT_I4, V_I4(&at) = chosen;
		if (SUCCEEDED(IHTMLSelectElement_item(list, at, none, &item)) && item &&
			SUCCEEDED(IDispatch_QueryInterface(item, &IID_IHTMLOptionElement, (void **)&option)) && option) {
			BSTR text = NULL;
			if (SUCCEEDED(IHTMLOptionElement_get_text(option, &text))) {
				set(s->value, text);
			}
			SysFreeString(text);
			IHTMLOptionElement_Release(option);
		}
		if (item) {
			IDispatch_Release(item);
		}
	}
	IHTMLSelectElement_Release(list);
}

/* A table's caption, its name: the first of the elements in it that is one. */
static void caption_of(IHTMLElement *table, wchar_t *name) {
	IHTMLDOMNode *node = NULL, *c = NULL, *next = NULL;
	if (FAILED(IHTMLElement_QueryInterface(table, &IID_IHTMLDOMNode, (void **)&node)) || !node) {
		return;
	}
	if (FAILED(IHTMLDOMNode_get_firstChild(node, &c))) {
		c = NULL;
	}
	while (c) {
		IHTMLElement *e = NULL;
		if (!name[0] && SUCCEEDED(IHTMLDOMNode_QueryInterface(c, &IID_IHTMLElement, (void **)&e)) && e) {
			wchar_t tag[16];
			html_tag(e, tag, ARRAYSIZE(tag));
			if (!_wcsicmp(tag, L"CAPTION")) {
				html_inner_text(e, name);
			}
			IHTMLElement_Release(e);
		}
		if (FAILED(IHTMLDOMNode_get_nextSibling(c, &next))) {
			next = NULL;
		}
		IHTMLDOMNode_Release(c);
		c = name[0] ? (next ? (IHTMLDOMNode_Release(next), NULL) : NULL) : next;
	}
	IHTMLDOMNode_Release(node);
}

static const wchar_t *landmark(const wchar_t *tag, const wchar_t *role) {
	static const wchar_t *const ROLES[] = {L"navigation", L"main", L"banner", L"contentinfo", L"complementary", L"search", L"region", NULL};
	if (role && listed(role, ROLES)) {
		return role;
	}
	return !_wcsicmp(tag, L"NAV") ? L"navigation" : !_wcsicmp(tag, L"MAIN") ? L"main" : !_wcsicmp(tag, L"ASIDE") ? L"complementary" : NULL;
}

int html_describe(IHTMLElement *e, const wchar_t *tag, const wchar_t *label, access_snapshot *s, wchar_t *target, int room) {
	memset(s, 0, sizeof(*s));
	target[0] = 0;
	BSTR aria = attribute(e, L"aria-label"), title = attribute(e, L"title"), role = attribute(e, L"role");
	wchar_t low[16];
	int how = HTML_GATHER, i = 0;
	for (; tag[i] && i < (int)ARRAYSIZE(low) - 1; i++) {
		low[i] = towlower(tag[i]);
	}
	low[i] = 0;
	add_attribute(s, L"tag", low);
	set(s->name, aria);
	s->role = ROLE_SECTION, s->states = STATE_READ_ONLY;
	const wchar_t *kind = landmark(tag, role);
	if (kind) {
		s->role = ROLE_LANDMARK;
		add_attribute(s, L"xml-roles", kind);
	} else if ((tag[0] == 'H' || tag[0] == 'h') && tag[1] >= '1' && tag[1] <= '6' && !tag[2]) {
		s->role = ROLE_HEADING, s->level = (uint16_t)(tag[1] - '0');
	} else if (role && !_wcsicmp(role, L"heading")) {
		BSTR level = attribute(e, L"aria-level");
		s->role = ROLE_HEADING, s->level = (uint16_t)(level && _wtoi(level) > 0 ? _wtoi(level) : 2);
		SysFreeString(level);
	} else if (!_wcsicmp(tag, L"A")) {
		IHTMLAnchorElement *a = NULL;
		BSTR href = NULL;
		s->role = ROLE_LINK, s->states = STATE_FOCUSABLE;
		if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLAnchorElement, (void **)&a)) && a) {
			if (SUCCEEDED(IHTMLAnchorElement_get_href(a, &href)) && href) {
				wcsncpy(target, href, (size_t)room - 1);
				target[room - 1] = 0;
			}
			SysFreeString(href);
			IHTMLAnchorElement_Release(a);
		}
	} else if (!_wcsicmp(tag, L"P")) {
		s->role = ROLE_PARAGRAPH;
	} else if (!_wcsicmp(tag, L"UL") || !_wcsicmp(tag, L"OL") || !_wcsicmp(tag, L"MENU") || !_wcsicmp(tag, L"DIR")) {
		s->role = ROLE_LIST;
	} else if (!_wcsicmp(tag, L"LI")) {
		s->role = ROLE_LIST_ITEM;
	} else if (!_wcsicmp(tag, L"TABLE")) {
		s->role = ROLE_TABLE;
		caption_of(e, s->name);
	} else if (!_wcsicmp(tag, L"TR")) {
		s->role = ROLE_PANE;
	} else if (!_wcsicmp(tag, L"TD") || !_wcsicmp(tag, L"TH")) {
		BSTR scope = !_wcsicmp(tag, L"TH") ? attribute(e, L"scope") : NULL;
		s->role = _wcsicmp(tag, L"TH") ? ROLE_CELL : scope && !_wcsicmp(scope, L"row") ? ROLE_ROW_HEADER : ROLE_COLUMN_HEADER;
		SysFreeString(scope);
	} else if (!_wcsicmp(tag, L"IMG")) {
		BSTR alt = attribute(e, L"alt");
		s->role = ROLE_IMAGE, how = HTML_LEAF;
		set(s->name, alt);
		SysFreeString(alt);
	} else if (!_wcsicmp(tag, L"INPUT")) {
		how = describe_input(e, s);
	} else if (!_wcsicmp(tag, L"BUTTON")) {
		s->role = ROLE_BUTTON, s->states = STATE_FOCUSABLE, how = HTML_LEAF;
		html_inner_text(e, s->name);
	} else if (!_wcsicmp(tag, L"SELECT")) {
		describe_select(e, s);
		how = HTML_LEAF;
	} else if (!_wcsicmp(tag, L"TEXTAREA")) {
		IHTMLTextAreaElement *area = NULL;
		VARIANT_BOOL read_only = VARIANT_FALSE;
		s->role = ROLE_ENTRY, s->states = STATE_FOCUSABLE | STATE_MULTI_LINE, how = HTML_LEAF | HTML_VALUE_TEXT;
		keep_field_text(NULL);
		if (SUCCEEDED(IHTMLElement_QueryInterface(e, &IID_IHTMLTextAreaElement, (void **)&area)) && area) {
			BSTR value = NULL;
			IHTMLTextAreaElement_get_value(area, &value);
			set(s->value, value);
			keep_field_text(value);
			SysFreeString(value);
			s->states |= SUCCEEDED(IHTMLTextAreaElement_get_readOnly(area, &read_only)) && read_only ? STATE_READ_ONLY : STATE_EDITABLE;
			IHTMLTextAreaElement_Release(area);
		}
	} else if (!_wcsicmp(tag, L"HR")) {
		s->role = ROLE_SEPARATOR, how = HTML_LEAF;
	} else if (!_wcsicmp(tag, L"FORM") || (role && !_wcsicmp(role, L"form"))) {
		s->role = ROLE_FORM;
		add_attribute(s, L"xml-roles", L"form");
	} else if (!_wcsicmp(tag, L"FIELDSET")) {
		s->role = ROLE_GROUPING;
	} else if (!_wcsicmp(tag, L"INS") || !_wcsicmp(tag, L"DEL") || !_wcsicmp(tag, L"MARK")) {
		s->role = !_wcsicmp(tag, L"INS") ? ROLE_INSERTION : !_wcsicmp(tag, L"DEL") ? ROLE_DELETION : ROLE_MARK;
	} else if (!_wcsicmp(tag, L"IFRAME")) {
		how = HTML_LEAF;
	}
	/* What names it: a link, a heading and a button by their words, an image inside a link by its text; a field by
	 * its label, else its title. */
	if (s->role == ROLE_LINK || s->role == ROLE_HEADING) {
		html_inner_text(e, s->name);
	}
	if (s->role == ROLE_ENTRY || s->role == ROLE_PASSWORD_ENTRY || s->role == ROLE_CHECK_BOX || s->role == ROLE_RADIO_BUTTON || s->role == ROLE_COMBO_BOX ||
		s->role == ROLE_LIST || s->role == ROLE_SLIDER) {
		set(s->name, html_label_for(e));
		set(s->name, label);
	}
	if (!s->name[0] && title) {
		set(s->name, title);
	} else {
		set(s->description, title);
	}
	if (is_set(e, L"disabled")) {
		s->states |= STATE_UNAVAILABLE;
	}
	if (is_set(e, L"required") || is_set(e, L"aria-required")) {
		s->states |= STATE_REQUIRED;
	}
	SysFreeString(aria), SysFreeString(title), SysFreeString(role);
	return how;
}
