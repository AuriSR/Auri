/* A page a program shows through IAccessible2, as browsers and the
 * programs made with them do (wine_ia2.c): its objects, each of which
 * answers MSAA, IAccessible2, and the interfaces of what it is (text,
 * links, cells, a table, a field's editable text). */
#ifndef AURI_WINE_IA2_FIXTURE_H
#define AURI_WINE_IA2_FIXTURE_H

#define COBJMACROS
#include <windows.h>
#include <oleacc.h>
#include <servprov.h>
#include "ia2.h"

/* Roles of IAccessible2 newer than Wine's IDL of it. */
#define IA2_ROLE_LANDMARK 0x42d

#define MOST_CHILDREN 12
#define TEXT_ROOM 128

typedef struct node node;
struct node {
	IAccessible2 a2;
	IServiceProvider sp;
	IAccessibleHypertext ht;
	IAccessibleHyperlink hl;
	IAccessibleTableCell cell;
	IAccessibleTable2 table;
	IAccessibleEditableText et;
	LONG uid;
	/* MSAA's role, IAccessible2's (0: MSAA's) and MSAA's states. */
	LONG role, ia2_role, states;
	AccessibleStates ia2_states;
	const wchar_t *name, *attributes;
	/* Where a link leads. */
	const wchar_t *target;
	/* The text of a piece of text or a field, or of a cell. */
	wchar_t text[TEXT_ROOM];
	/* It has text (IAccessibleText): its own, or that of what is inside it, with a placeholder for each object
	 * that is not a piece of text. */
	int has_text;
	int caret;
	/* Of a cell: its row and its column, from 0. */
	int row, column;
	node *parent;
	node *children[MOST_CHILDREN];
	int n;
};

extern HWND g_window;
extern node *g_focus;

/* The objects of the page (wine_ia2.c). */
node *node_by_uid(LONG uid);
node *table_cell(node *table, int row, int column);
/* What a node does when activated (a link followed, a check box checked, a button pressed): false when nothing. */
int node_activate(node *n);
void node_focus(node *n);
RECT node_area(node *n);
/* Text put in a field, or taken out of it, and the events of it. */
int field_insert(node *n, LONG offset, const wchar_t *text);
int field_delete(node *n, LONG start, LONG end);

/* The interfaces (wine_ia2_acc.c, wine_ia2_text.c). */
void node_init_com(node *n);
void node_init_text(node *n);
/* The text of a node as IAccessibleText gives it, into `out` (at least TEXT_ROOM * MOST_CHILDREN). */
int node_text(node *n, wchar_t *out, int room);
/* Where an object inside a node's text is, as a character offset, -1 when it is a piece of text. */
LONG node_offset_in_parent(node *n);
int is_text_piece(node *n);
HRESULT bstr(const wchar_t *t, BSTR *out);

#define NODE_OF(p, field) ((node *)((char *)(p) - offsetof(node, field)))

#endif
