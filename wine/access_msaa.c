/* The objects a program gives of its own (MSAA: an IAccessible it answers
 * WM_GETOBJECT with), read as NVDA reads them: a control it draws itself,
 * or a whole window a toolkit draws (Qt's), whose parts are no windows.
 * Windows' own controls are read by their class (access_read.c); only a
 * window of another class is asked for one, and a window that gives none
 * is asked again a while later.
 *
 * An object is the IAccessible and a child id, as MSAA has them; those
 * Auri is told of are kept in a table, an object's item its place there
 * and the time the place was taken, with ITEM_TAG in its top bits (a menu
 * item has MENU_TAG, a tree item of a program of 32 bits both bits). An
 * object of IAccessible2's is named by its unique id instead (IA2_TAG),
 * which the window's object finds it by as a child id, the same however
 * it was come to. The window itself, item 0, is the program's object of
 * its client area, or, of a window that gives UI Automation's elements
 * alone, the object that stands for its root element (access_uia.c). Everything here runs on the access thread, which has
 * COM for it. */
#define COBJMACROS
#include "access.h"
#include "access_ia2.h"
#include "access_uia.h"

#include <oleacc.h>
#include <stdlib.h>
#include <wchar.h>

#define ITEM_TAG ((int64_t)2 << 62)
#define MOST_OBJECTS 4096
#define MOST_WINDOWS 64
/* A window that gives no IAccessible of its own is asked again after this long. */
#define ASK_AGAIN_MS 5000
/* A program that answered this long ago is taken to answer still. */
#define ANSWERED_MS 1000
#define MOST_CHILDREN 2048

typedef struct {
	HWND window;
	IAccessible *acc;
	IUnknown *identity;
	LONG child;
	uint32_t time;
	/* IAccessible2's unique id, as a child id of the window's object (0: none). */
	LONG uid;
} object;

typedef struct {
	HWND window;
	IAccessible *root;
	IUnknown *identity;
	DWORD asked, answered;
} window;

static object g_objects[MOST_OBJECTS];
static window g_windows[MOST_WINDOWS];
static int g_next_object, g_next_window;
static uint32_t g_time;

static IUnknown *identity_of(IAccessible *acc) {
	IUnknown *identity = NULL;
	return SUCCEEDED(IAccessible_QueryInterface(acc, &IID_IUnknown, (void **)&identity)) ? identity : NULL;
}

static void forget_window(window *k) {
	if (k->root) {
		IAccessible_Release(k->root);
	}
	if (k->identity) {
		IUnknown_Release(k->identity);
	}
	*k = (window){0};
}

/* The program's object of the client area of `w`, when it gives one of its own. */
static window *window_of(HWND w) {
	if (!w || !IsWindow(w) || access_known_control(w) || access_class_is(w, L"#32768") || access_class_is(w, L"#32770")) {
		return NULL;
	}
	DWORD now = GetTickCount();
	window *k = NULL;
	for (int i = 0; i < MOST_WINDOWS; i++) {
		if (g_windows[i].window && !IsWindow(g_windows[i].window)) {
			forget_window(&g_windows[i]);
		}
		if (g_windows[i].window == w) {
			k = &g_windows[i];
		}
	}
	if (k && (k->root || now - k->asked < ASK_AGAIN_MS)) {
		return k->root ? k : NULL;
	}
	if (!k) {
		k = &g_windows[g_next_window];
		g_next_window = (g_next_window + 1) % MOST_WINDOWS;
		forget_window(k);
	}
	k->window = w, k->asked = now;
	DWORD_PTR answer = 0;
	IAccessible *root = NULL;
	if (!SendMessageTimeoutW(w, WM_GETOBJECT, 0, (LPARAM)OBJID_CLIENT, SMTO_ABORTIFHUNG | SMTO_BLOCK, ACCESS_ANSWER_MS, &answer)) {
		return NULL;
	}
	if ((LRESULT)answer > 0) {
		if (FAILED(ObjectFromLresult((LRESULT)answer, &IID_IAccessible, 0, (void **)&root))) {
			root = NULL;
		}
	} else {
		/* A window that gives UI Automation's elements alone (Qt's, WPF's): read through them (access_uia.c). */
		root = access_uia_root(w);
	}
	if (!root) {
		return NULL;
	}
	k->root = root, k->identity = identity_of(root);
	return k;
}

int access_has_msaa(HWND w) {
	return window_of(w) != NULL;
}

int access_msaa_is_uia(HWND w) {
	window *k = window_of(w);
	return k && access_uia_element(k->root);
}

int access_is_msaa(access_object o) {
	return (o.item & ((int64_t)3 << 62)) == ITEM_TAG;
}

int access_is_ia2(access_object o) {
	return (o.item & ((int64_t)7 << 61)) == IA2_TAG;
}

static int answers(window *k);
static object *ia2_object(access_object o);

static object *object_at(access_object o) {
	if (access_is_ia2(o)) {
		return ia2_object(o);
	}
	if (!access_is_msaa(o)) {
		return NULL;
	}
	int at = (int)(o.item & 0xFFFF);
	uint32_t time = (uint32_t)((uint64_t)o.item >> 16);
	object *e = at < MOST_OBJECTS ? &g_objects[at] : NULL;
	return e && e->acc && e->time == time && e->window == o.window && IsWindow(e->window) ? e : NULL;
}

static VARIANT self_of(LONG child) {
	VARIANT v;
	VariantInit(&v);
	V_VT(&v) = VT_I4, V_I4(&v) = child;
	return v;
}

/* The item an object of the table is told by. */
static access_object item_of(const object *e, int at) {
	return (access_object){e->window, e->uid ? IA2_TAG | (uint32_t)e->uid : ITEM_TAG | ((int64_t)e->time << 16) | at};
}

/* The object Auri is told of for `child` of `acc` in `w`: the window itself for its root object. */
access_object access_msaa_told(HWND w, IAccessible *acc, LONG child) {
	window *k = window_of(w);
	IUnknown *identity = identity_of(acc);
	if (k && child == CHILDID_SELF && identity && identity == k->identity) {
		IUnknown_Release(identity);
		return (access_object){w, 0};
	}
	/* A child id below 0 is an object's unique id (IAccessible2's): the object it names. */
	IDispatch *named_by = NULL;
	IAccessible *object_named = NULL;
	if (child < 0 && IAccessible_get_accChild(acc, self_of(child), &named_by) == S_OK && named_by) {
		if (SUCCEEDED(IDispatch_QueryInterface(named_by, &IID_IAccessible, (void **)&object_named)) && object_named) {
			if (identity) {
				IUnknown_Release(identity);
			}
			access_object found = access_msaa_told(w, object_named, CHILDID_SELF);
			IAccessible_Release(object_named);
			IDispatch_Release(named_by);
			return found;
		}
		IDispatch_Release(named_by);
	}
	/* Of IAccessible2's: its unique id, in the window it says it is in (when that window has objects of its own). */
	LONG uid = 0;
	IAccessible2 *a2 = child == CHILDID_SELF ? ia2_of(acc) : NULL;
	if (a2) {
		HWND in = w;
		if (ia2_identity(a2, w, &uid, &in) && (in == w || window_of(in))) {
			w = in;
		} else {
			uid = 0;
		}
		IAccessible2_Release(a2);
	}
	for (int i = 0; i < MOST_OBJECTS; i++) {
		object *e = &g_objects[i];
		if (e->acc && e->window == w && e->child == child && (uid ? e->uid == uid : (identity ? e->identity == identity : e->acc == acc))) {
			if (identity) {
				IUnknown_Release(identity);
			}
			return item_of(e, i);
		}
	}
	int at = g_next_object;
	g_next_object = (g_next_object + 1) % MOST_OBJECTS;
	object *e = &g_objects[at], old = *e;
	/* The new one is held before the old one is let go: the two may be the same object. */
	IAccessible_AddRef(acc);
	/* A time of 0 is no object's. */
	*e = (object){w, acc, identity, child, ++g_time ? g_time : ++g_time, uid};
	if (old.acc) {
		IAccessible_Release(old.acc);
	}
	if (old.identity) {
		IUnknown_Release(old.identity);
	}
	return item_of(e, at);
}

#define told access_msaa_told

/* An object of IAccessible2's: kept, or found again by its id as a child id of the window's object. */
static object *ia2_object(access_object o) {
	LONG uid = (LONG)(uint32_t)o.item;
	for (int i = 0; i < MOST_OBJECTS; i++) {
		if (g_objects[i].acc && g_objects[i].uid == uid && g_objects[i].window == o.window) {
			return IsWindow(o.window) ? &g_objects[i] : NULL;
		}
	}
	window *k = window_of(o.window);
	IDispatch *found = NULL;
	IAccessible *acc = NULL;
	VARIANT id = self_of(uid);
	if (!k || !answers(k) || IAccessible_get_accChild(k->root, id, &found) != S_OK || !found) {
		return NULL;
	}
	if (FAILED(IDispatch_QueryInterface(found, &IID_IAccessible, (void **)&acc))) {
		acc = NULL;
	}
	IDispatch_Release(found);
	if (!acc) {
		return NULL;
	}
	access_object again = told(o.window, acc, CHILDID_SELF);
	IAccessible_Release(acc);
	if (again.window != o.window || again.item != o.item) {
		return NULL;
	}
	for (int i = 0; i < MOST_OBJECTS; i++) {
		if (g_objects[i].acc && g_objects[i].uid == uid && g_objects[i].window == o.window) {
			return &g_objects[i];
		}
	}
	return NULL;
}

/* The text MSAA answered with into `out`, and freed: `text` is read once the question is answered. */
static void text_of(HRESULT got, BSTR *text, wchar_t *out, int room) {
	if (got == S_OK && *text) {
		wcsncpy(out, *text, room - 1);
		out[room - 1] = 0;
	}
	SysFreeString(*text);
	*text = NULL;
}

/* What MSAA says of `child` of `acc`. */
static void read_msaa(IAccessible *acc, LONG child, access_snapshot *s) {
	VARIANT self = self_of(child), got;
	BSTR text = NULL;
	text_of(IAccessible_get_accName(acc, self, &text), &text, s->name, ACCESS_TEXT);
	text_of(IAccessible_get_accValue(acc, self, &text), &text, s->value, ACCESS_TEXT);
	text_of(IAccessible_get_accDescription(acc, self, &text), &text, s->description, ACCESS_TEXT);
	text_of(IAccessible_get_accKeyboardShortcut(acc, self, &text), &text, s->shortcut, ARRAYSIZE(s->shortcut));
	LONG role = 0, state = 0;
	VariantInit(&got);
	if (IAccessible_get_accRole(acc, self, &got) == S_OK && V_VT(&got) == VT_I4) {
		role = V_I4(&got);
	}
	VariantClear(&got);
	if (IAccessible_get_accState(acc, self, &got) == S_OK && V_VT(&got) == VT_I4) {
		state = V_I4(&got);
	}
	VariantClear(&got);
	s->states = access_msaa_states(state);
	s->role = access_msaa_role(role, &s->states);
	/* A protected text is a password; one that may be written in is editable. */
	if (s->role == ROLE_ENTRY) {
		s->role = (state & STATE_SYSTEM_PROTECTED) ? ROLE_PASSWORD_ENTRY : ROLE_ENTRY;
		s->states |= (state & STATE_SYSTEM_READONLY) ? 0 : STATE_EDITABLE;
	}
	/* A tree item's value is its level, as MSAA has it. */
	if (s->role == ROLE_TREE_ITEM && s->value[0]) {
		s->level = (uint16_t)wcstoul(s->value, NULL, 10);
		s->value[0] = 0;
	}
	LONG left, top, width, height;
	if (IAccessible_accLocation(acc, &left, &top, &width, &height, self) == S_OK) {
		s->area = (RECT){left, top, left + width, top + height};
	}
	LONG count = 0;
	if (child == CHILDID_SELF && IAccessible_get_accChildCount(acc, &count) == S_OK) {
		s->children = count;
	}
	/* What IAccessible2 says besides. */
	IAccessible2 *a2 = child == CHILDID_SELF ? ia2_of(acc) : NULL;
	if (a2) {
		ia2_read(a2, s);
		IAccessible2_Release(a2);
	}
}

/* A program that does not answer is not asked through COM, which would wait for it as long as it hangs;
 * one that answered a moment ago is not asked again. */
static int answers(window *k) {
	if (GetTickCount() - k->answered < ANSWERED_MS) {
		return 1;
	}
	DWORD_PTR unused = 0;
	if (!SendMessageTimeoutW(k->window, WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, ACCESS_ANSWER_MS, &unused)) {
		return 0;
	}
	k->answered = GetTickCount();
	return 1;
}

/* The IAccessible of an object and its child id, held for the caller (the table may let it go meanwhile). */
IAccessible *access_msaa_acc(access_object o, LONG *child) {
	window *k = window_of(o.window);
	object *e = o.item ? object_at(o) : NULL;
	if (!k || (o.item && !e) || !answers(k)) {
		return NULL;
	}
	IAccessible *acc = e ? e->acc : k->root;
	*child = e ? e->child : CHILDID_SELF;
	IAccessible_AddRef(acc);
	return acc;
}

int access_msaa_read(access_object o, access_snapshot *s) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return 0;
	}
	access_class(o.window, s->kind, ARRAYSIZE(s->kind));
	read_msaa(acc, child, s);
	IAccessible_Release(acc);
	return 1;
}

void access_msaa_read_window(HWND w, access_snapshot *s) {
	LONG child;
	IAccessible *acc = access_msaa_acc((access_object){w, 0}, &child);
	if (!acc) {
		return;
	}
	access_snapshot msaa = {0};
	msaa.children = -1;
	read_msaa(acc, CHILDID_SELF, &msaa);
	IAccessible_Release(acc);
	s->children = msaa.children > MOST_CHILDREN ? MOST_CHILDREN : msaa.children;
	/* A top-level window keeps what it is and its title; a control is what the program says. */
	if (!s->top_level) {
		s->role = msaa.role, s->states = msaa.states | (s->states & (STATE_FOCUSED | STATE_INVISIBLE | STATE_UNAVAILABLE));
		if (msaa.name[0]) {
			wcscpy(s->name, msaa.name);
		}
		wcscpy(s->value, msaa.value), wcscpy(s->description, msaa.description), wcscpy(s->shortcut, msaa.shortcut);
		wcscpy(s->attributes, msaa.attributes);
		s->level = msaa.level, s->position = msaa.position, s->count = msaa.count;
	}
}

/* The object a VARIANT of MSAA names, as `acc` gives it: a child id of it, or an object of its own. */
static int named(HWND w, IAccessible *acc, VARIANT *v, access_object *out) {
	if (V_VT(v) == VT_I4) {
		*out = told(w, acc, V_I4(v));
		return 1;
	}
	if (V_VT(v) != VT_DISPATCH || !V_DISPATCH(v)) {
		return 0;
	}
	IAccessible *child = NULL;
	if (FAILED(IDispatch_QueryInterface(V_DISPATCH(v), &IID_IAccessible, (void **)&child)) || !child) {
		return 0;
	}
	/* A window of its own inside (Windows' object of it): read as a window. */
	IOleWindow *ole = NULL;
	HWND inside = NULL;
	if (SUCCEEDED(IAccessible_QueryInterface(child, &IID_IOleWindow, (void **)&ole)) && ole) {
		IOleWindow_GetWindow(ole, &inside);
		IOleWindow_Release(ole);
	}
	*out = inside && inside != w && IsChild(w, inside) ? (access_object){inside, 0} : told(w, child, CHILDID_SELF);
	IAccessible_Release(child);
	return 1;
}

int access_msaa_children(access_object o, access_object *out, int room) {
	LONG child, count = 0;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return -1;
	}
	int n = 0;
	if (child == CHILDID_SELF && IAccessible_get_accChildCount(acc, &count) == S_OK && count > 0) {
		count = count > MOST_CHILDREN ? MOST_CHILDREN : count;
		VARIANT *children = calloc((size_t)count, sizeof(VARIANT));
		LONG got = 0;
		if (children && SUCCEEDED(AccessibleChildren(acc, 0, count, children, &got))) {
			for (LONG i = 0; i < got; i++) {
				access_object found;
				if (named(o.window, acc, &children[i], &found)) {
					if (out && n < room) {
						out[n] = found;
					}
					n++;
				}
				VariantClear(&children[i]);
			}
		}
		free(children);
	}
	IAccessible_Release(acc);
	return n;
}

int access_msaa_from_event(HWND w, LONG object, LONG child, access_object *out) {
	LONG self;
	IAccessible *root = object == OBJID_CLIENT ? access_msaa_acc((access_object){w, 0}, &self) : NULL;
	if (!root) {
		return 0;
	}
	/* A child id the root knows: an object of its own, or a part of it. */
	IDispatch *own = NULL;
	int done = 1;
	if (child == CHILDID_SELF) {
		*out = (access_object){w, 0};
	} else if (IAccessible_get_accChild(root, self_of(child), &own) == S_OK && own) {
		VARIANT v;
		VariantInit(&v);
		V_VT(&v) = VT_DISPATCH, V_DISPATCH(&v) = own;
		done = named(w, root, &v, out);
		VariantClear(&v);
	} else {
		*out = told(w, root, child);
	}
	IAccessible_Release(root);
	return done;
}

void access_msaa_stop(void) {
	for (int i = 0; i < MOST_OBJECTS; i++) {
		if (g_objects[i].acc) {
			IAccessible_Release(g_objects[i].acc);
		}
		if (g_objects[i].identity) {
			IUnknown_Release(g_objects[i].identity);
		}
		g_objects[i] = (object){0};
	}
	for (int i = 0; i < MOST_WINDOWS; i++) {
		forget_window(&g_windows[i]);
	}
}
