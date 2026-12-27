// What JavaFX tells of a node to a screen reader, asked by name: the
// attributes, roles and actions are values of enumerations that newer JavaFX
// has more of than older, and a control of a program's own answers for those
// it knows. A question a node cannot answer has no answer; it is no error.
package auri.java.fx;

import java.lang.reflect.Method;
import java.util.HashMap;
import java.util.Map;

import javafx.scene.AccessibleAction;
import javafx.scene.AccessibleAttribute;
import javafx.scene.AccessibleRole;
import javafx.scene.Node;

final class Attr {
    private Attr() {
    }

    private static final Map<String, Object> ATTRIBUTES = new HashMap<String, Object>();
    private static final Map<String, Object> ACTIONS = new HashMap<String, Object>();
    private static final Object NONE = new Object();

    private static synchronized AccessibleAttribute attribute(String name) {
        Object known = ATTRIBUTES.get(name);
        if (known == null) {
            try {
                known = AccessibleAttribute.valueOf(name);
            } catch (IllegalArgumentException older) {
                known = NONE;
            }
            ATTRIBUTES.put(name, known);
        }
        return known == NONE ? null : (AccessibleAttribute) known;
    }

    private static synchronized AccessibleAction action(String name) {
        Object known = ACTIONS.get(name);
        if (known == null) {
            try {
                known = AccessibleAction.valueOf(name);
            } catch (IllegalArgumentException older) {
                known = NONE;
            }
            ACTIONS.put(name, known);
        }
        return known == NONE ? null : (AccessibleAction) known;
    }

    /** What `node` answers; null for no answer. */
    static Object get(Node node, String name, Object... parameters) {
        AccessibleAttribute attribute = node == null ? null : attribute(name);
        if (attribute == null) {
            return null;
        }
        try {
            return node.queryAccessibleAttribute(attribute, parameters);
        } catch (RuntimeException unanswered) {
            // A control that does not expect the question, or is between two states.
            return null;
        }
    }

    static String text(Node node, String name, Object... parameters) {
        Object answer = get(node, name, parameters);
        return answer instanceof String ? (String) answer : "";
    }

    /** `otherwise` for no answer. */
    static int number(Node node, String name, int otherwise, Object... parameters) {
        Object answer = get(node, name, parameters);
        return answer instanceof Number ? ((Number) answer).intValue() : otherwise;
    }

    static Double real(Node node, String name) {
        Object answer = get(node, name);
        return answer instanceof Number ? Double.valueOf(((Number) answer).doubleValue()) : null;
    }

    /** Null for no answer: a node that is not asked whether it is checked is neither. */
    static Boolean flag(Node node, String name) {
        Object answer = get(node, name);
        return answer instanceof Boolean ? (Boolean) answer : null;
    }

    static boolean is(Node node, String name) {
        return Boolean.TRUE.equals(get(node, name));
    }

    static Node node(Node node, String name, Object... parameters) {
        Object answer = get(node, name, parameters);
        return answer instanceof Node ? (Node) answer : null;
    }

    /** A control of a program's own that the keyboard goes to and that tells JavaFX no role. */
    static final String OWN = "OWN";

    /**
     * The name of the role of a node: "NODE" for one that has none. A control of a program's own that the keyboard
     * goes to and that tells no role is what it offers: a text that is written into, when it offers its text and its
     * caret as JavaFX's own text controls do (the code editors built on other libraries), else an object of its own.
     */
    static String role(Node node) {
        try {
            AccessibleRole role = node.getAccessibleRole();
            String name = role == null ? "NODE" : role.name();
            if ((name.equals("NODE") || name.equals("PARENT")) && node.isFocusTraversable()) {
                return Texts.offers(node) ? "TEXT_AREA" : OWN;
            }
            return name;
        } catch (RuntimeException unanswered) {
            return "NODE";
        }
    }

    /** Do `name` to the node; false when JavaFX knows no such action. */
    static boolean act(Node node, String name, Object... parameters) {
        AccessibleAction action = action(name);
        if (action == null) {
            return false;
        }
        node.executeAccessibleAction(action, parameters);
        return true;
    }

    // What a control offers beside its attributes, by the name of its method: the controls are no part of what the
    // agent is compiled against, and one of a program's own may offer the same under the same name.

    // By the class itself, and kept no longer than it: two classes of one name from two loaders are two, and a
    // class a program lets go is let go here.
    private static final Map<Class<?>, Map<String, Object>> METHODS = new java.util.WeakHashMap<Class<?>, Map<String, Object>>();

    private static Method method(Class<?> type, String name, Class<?>... takes) {
        StringBuilder named = new StringBuilder(name);
        for (Class<?> taken : takes) {
            named.append(',').append(taken.getName());
        }
        String key = named.toString();
        synchronized (METHODS) {
            Map<String, Object> ofType = METHODS.get(type);
            if (ofType == null) {
                ofType = new HashMap<String, Object>();
                METHODS.put(type, ofType);
            }
            Object known = ofType.get(key);
            if (known == null) {
                known = NONE;
                try {
                    Method found = type.getMethod(name, takes);
                    // A public method of a class that is not public is called through the public one it overrides.
                    for (Class<?> up = found.getDeclaringClass().getSuperclass();
                            up != null && !java.lang.reflect.Modifier.isPublic(found.getDeclaringClass().getModifiers());
                            up = up.getSuperclass()) {
                        try {
                            found = up.getMethod(name, takes);
                        } catch (NoSuchMethodException none) {
                            break;
                        }
                    }
                    known = found;
                } catch (NoSuchMethodException none) {
                    // Not offered.
                } catch (RuntimeException | LinkageError refused) {
                    // Not to be had.
                }
                // What is found is held weakly through its class alone: a method names its class.
                ofType.put(key, known == NONE ? NONE : new java.lang.ref.WeakReference<Method>((Method) known));
                return known == NONE ? null : (Method) known;
            }
            if (known == NONE) {
                return null;
            }
            Method kept = (Method) ((java.lang.ref.WeakReference<?>) known).get();
            if (kept == null) {
                ofType.remove(key);
                return method(type, name, takes);
            }
            return kept;
        }
    }

    /** Call a public method without arguments; null when there is none or it fails. */
    static Object call(Object on, String name) {
        if (on == null) {
            return null;
        }
        Method method = method(on.getClass(), name);
        if (method == null) {
            return null;
        }
        try {
            return method.invoke(on);
        } catch (Exception | LinkageError failed) {
            return null;
        }
    }

    /** Call a public method that takes whole numbers; false when there is none or it fails. */
    static boolean callWith(Object on, String name, int... arguments) {
        if (on == null) {
            return false;
        }
        Class<?>[] takes = new Class<?>[arguments.length];
        Object[] given = new Object[arguments.length];
        for (int i = 0; i < arguments.length; i++) {
            takes[i] = int.class;
            given[i] = Integer.valueOf(arguments[i]);
        }
        Method method = method(on.getClass(), name, takes);
        if (method == null) {
            return false;
        }
        try {
            method.invoke(on, given);
            return true;
        } catch (Exception | LinkageError failed) {
            return false;
        }
    }

    /** Call a public method that takes two whole numbers, for what it gives; null when there is none or it fails. */
    static Object callOne(Object on, String name, int first, int second) {
        if (on == null) {
            return null;
        }
        Method method = method(on.getClass(), name, int.class, int.class);
        if (method == null) {
            return null;
        }
        try {
            return method.invoke(on, Integer.valueOf(first), Integer.valueOf(second));
        } catch (Exception | LinkageError failed) {
            return null;
        }
    }

    /** Call `name(int, String)`; false when there is none or it fails. */
    /** Call a public method that takes one number, for what it gives; null when there is none or it fails. */
    static Object callWith1(Object on, String name, int argument) {
        if (on == null) {
            return null;
        }
        Method method = method(on.getClass(), name, int.class);
        try {
            return method == null ? null : method.invoke(on, Integer.valueOf(argument));
        } catch (Exception | LinkageError failed) {
            return null;
        }
    }

    /** Call a public method that takes a number and an object of whatever class `second` is one of. */
    static boolean callWith2(Object on, String name, int first, Object second) {
        if (on == null || second == null) {
            return false;
        }
        try {
            // Through a public class: the models of the controls are of classes that are not.
            Class<?> type = on.getClass();
            while (type.getSuperclass() != null && !java.lang.reflect.Modifier.isPublic(type.getModifiers())) {
                type = type.getSuperclass();
            }
            for (Method method : type.getMethods()) {
                Class<?>[] takes = method.getParameterTypes();
                if (method.getName().equals(name) && takes.length == 2 && takes[0] == int.class && takes[1].isInstance(second)) {
                    method.invoke(on, Integer.valueOf(first), second);
                    return true;
                }
            }
        } catch (Exception | LinkageError failed) {
            // Not done.
        }
        return false;
    }

    static boolean callWith(Object on, String name, int at, String text) {
        if (on == null) {
            return false;
        }
        Method method = method(on.getClass(), name, int.class, String.class);
        if (method == null) {
            return false;
        }
        try {
            method.invoke(on, Integer.valueOf(at), text);
            return true;
        } catch (Exception | LinkageError failed) {
            return false;
        }
    }

    static boolean has(Object on, String name, Class<?>... takes) {
        return on != null && method(on.getClass(), name, takes) != null;
    }

    static String string(Object on, String name) {
        Object answer = call(on, name);
        return answer instanceof String ? (String) answer : "";
    }

    static int whole(Object on, String name, int otherwise) {
        Object answer = call(on, name);
        return answer instanceof Number ? ((Number) answer).intValue() : otherwise;
    }

    static boolean yes(Object on, String name) {
        return Boolean.TRUE.equals(call(on, name));
    }
}
