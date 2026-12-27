/*
 * Auri's way into a Java virtual machine that has no part for Java agents.
 *
 * A Java program is given Auri's agent while it runs through the virtual
 * machine's attach mechanism, or at its start. The usual form of an agent, a
 * Java archive, needs the module java.instrument, and the small runtimes many
 * programs bring leave it out; a library of machine code like this one is
 * loaded by every HotSpot. It does one thing: it has the virtual machine load
 * auri.agent.Loader from Auri's archive and call its start(String), with the
 * options it was given itself ("port=..;token=..;pid=..;jar=/path/auri-java.jar").
 *
 * Nothing here may harm the program: every call into the virtual machine is
 * checked, what goes wrong is cleared, and the program goes on as if Auri
 * were not there.
 */
#include <jni.h>
#include <jvmti.h>
#include <stdlib.h>
#include <string.h>

/* The class that was loaded for this process, kept so that a second call uses it again. */
static jclass loader_class;
/* The options of a program started with this library, kept until its virtual machine is ready. */
static char *start_options;

/* True, and nothing pending, when the last call into the virtual machine threw. */
static int threw(JNIEnv *env)
{
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
        return 1;
    }
    return 0;
}

/* A Java string of UTF-8 bytes: the paths of files are not always in the modified form JNI itself takes. */
static jstring text(JNIEnv *env, const char *bytes)
{
    jsize length = (jsize)strlen(bytes);
    jclass string_class = (*env)->FindClass(env, "java/lang/String");
    jmethodID from_bytes;
    jbyteArray array;
    jstring charset, made;

    if (threw(env) || string_class == NULL)
        return NULL;
    from_bytes = (*env)->GetMethodID(env, string_class, "<init>", "([BLjava/lang/String;)V");
    if (threw(env) || from_bytes == NULL)
        return NULL;
    array = (*env)->NewByteArray(env, length);
    if (threw(env) || array == NULL)
        return NULL;
    (*env)->SetByteArrayRegion(env, array, 0, length, (const jbyte *)bytes);
    charset = (*env)->NewStringUTF(env, "UTF-8");
    if (threw(env) || charset == NULL)
        return NULL;
    made = (jstring)(*env)->NewObject(env, string_class, from_bytes, array, charset);
    return threw(env) ? NULL : made;
}

/* The path after "jar=" in the options, copied; NULL when they name none. */
static char *archive_of(const char *options)
{
    const char *at = options;

    while (at != NULL && *at != '\0') {
        const char *end = strchr(at, ';');
        size_t length = end == NULL ? strlen(at) : (size_t)(end - at);

        if (length > 4 && strncmp(at, "jar=", 4) == 0) {
            char *path = malloc(length - 4 + 1);

            if (path == NULL)
                return NULL;
            memcpy(path, at + 4, length - 4);
            path[length - 4] = '\0';
            return path;
        }
        at = end == NULL ? NULL : end + 1;
    }
    return NULL;
}

/* auri.agent.Loader: the one the program already has, else one loaded from the archive. */
static jclass find_loader(JNIEnv *env, const char *archive)
{
    jclass found, loaders, files, uris, urls, url_loaders;
    jmethodID system_loader, load_class, new_file, to_uri, to_url, new_loader;
    jobject system, file, uri, url, loader;
    jobjectArray places;
    jstring name, path;

    if (loader_class != NULL)
        return loader_class;
    /* Given before as a Java agent: then the program's own loader has it. */
    found = (*env)->FindClass(env, "auri/agent/Loader");
    if (!threw(env) && found != NULL)
        return found;

    loaders = (*env)->FindClass(env, "java/lang/ClassLoader");
    if (threw(env) || loaders == NULL)
        return NULL;
    system_loader = (*env)->GetStaticMethodID(env, loaders, "getSystemClassLoader", "()Ljava/lang/ClassLoader;");
    if (threw(env) || system_loader == NULL)
        return NULL;
    system = (*env)->CallStaticObjectMethod(env, loaders, system_loader);
    if (threw(env))
        return NULL;
    load_class = (*env)->GetMethodID(env, loaders, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;");
    if (threw(env) || load_class == NULL)
        return NULL;

    files = (*env)->FindClass(env, "java/io/File");
    if (threw(env) || files == NULL)
        return NULL;
    new_file = (*env)->GetMethodID(env, files, "<init>", "(Ljava/lang/String;)V");
    to_uri = threw(env) ? NULL : (*env)->GetMethodID(env, files, "toURI", "()Ljava/net/URI;");
    if (threw(env) || new_file == NULL || to_uri == NULL)
        return NULL;
    uris = (*env)->FindClass(env, "java/net/URI");
    if (threw(env) || uris == NULL)
        return NULL;
    to_url = (*env)->GetMethodID(env, uris, "toURL", "()Ljava/net/URL;");
    if (threw(env) || to_url == NULL)
        return NULL;
    urls = (*env)->FindClass(env, "java/net/URL");
    if (threw(env) || urls == NULL)
        return NULL;
    url_loaders = (*env)->FindClass(env, "java/net/URLClassLoader");
    if (threw(env) || url_loaders == NULL)
        return NULL;
    new_loader = (*env)->GetMethodID(env, url_loaders, "<init>", "([Ljava/net/URL;Ljava/lang/ClassLoader;)V");
    if (threw(env) || new_loader == NULL)
        return NULL;

    path = text(env, archive);
    if (path == NULL)
        return NULL;
    file = (*env)->NewObject(env, files, new_file, path);
    if (threw(env) || file == NULL)
        return NULL;
    uri = (*env)->CallObjectMethod(env, file, to_uri);
    if (threw(env) || uri == NULL)
        return NULL;
    url = (*env)->CallObjectMethod(env, uri, to_url);
    if (threw(env) || url == NULL)
        return NULL;
    places = (*env)->NewObjectArray(env, 1, urls, url);
    if (threw(env) || places == NULL)
        return NULL;
    loader = (*env)->NewObject(env, url_loaders, new_loader, places, system);
    if (threw(env) || loader == NULL)
        return NULL;
    name = (*env)->NewStringUTF(env, "auri.agent.Loader");
    if (threw(env) || name == NULL)
        return NULL;
    found = (jclass)(*env)->CallObjectMethod(env, loader, load_class, name);
    if (threw(env) || found == NULL)
        return NULL;
    return found;
}

/* Have the agent start, or take the options of another Auri. 0 when it was asked to. */
static jint start(JNIEnv *env, const char *options)
{
    char *archive = archive_of(options);
    jclass loader;
    jmethodID start_method;
    jstring given;
    jint result = JNI_ERR;

    if (archive == NULL)
        return JNI_ERR;
    /* Room for what is made here, given back at the end: the thread that calls is the virtual machine's own. */
    if ((*env)->PushLocalFrame(env, 32) != 0) {
        threw(env);
        free(archive);
        return JNI_ERR;
    }
    loader = find_loader(env, archive);
    if (loader != NULL) {
        if (loader_class == NULL) {
            loader_class = (jclass)(*env)->NewGlobalRef(env, loader);
            threw(env);
        }
        start_method = (*env)->GetStaticMethodID(env, loader, "start", "(Ljava/lang/String;)V");
        if (!threw(env) && start_method != NULL) {
            given = text(env, options);
            if (given != NULL) {
                (*env)->CallStaticVoidMethod(env, loader, start_method, given);
                if (!threw(env))
                    result = JNI_OK;
            }
        }
    }
    (*env)->PopLocalFrame(env, NULL);
    free(archive);
    return result;
}

/* Given to a program that runs: the attach mechanism calls this on a thread of the virtual machine. */
JNIEXPORT jint JNICALL Agent_OnAttach(JavaVM *vm, char *options, void *reserved)
{
    JNIEnv *env = NULL;

    (void)reserved;
    if (options == NULL || (*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK || env == NULL)
        return JNI_ERR;
    return start(env, options);
}

/* The virtual machine of a program started with this library is ready for Java. */
static void JNICALL on_ready(jvmtiEnv *jvmti, JNIEnv *env, jthread thread)
{
    (void)jvmti;
    (void)thread;
    if (start_options != NULL) {
        start(env, start_options);
        free(start_options);
        start_options = NULL;
    }
}

/*
 * Given to a program at its start (-agentpath): nothing of Java runs yet, so
 * the agent is started when the virtual machine says it is ready. Always
 * answers that all is well: a program must start whatever becomes of Auri.
 */
JNIEXPORT jint JNICALL Agent_OnLoad(JavaVM *vm, char *options, void *reserved)
{
    jvmtiEnv *jvmti = NULL;
    jvmtiEventCallbacks callbacks;

    (void)reserved;
    if (options == NULL || (*vm)->GetEnv(vm, (void **)&jvmti, JVMTI_VERSION_1_0) != JNI_OK || jvmti == NULL)
        return JNI_OK;
    start_options = strdup(options);
    if (start_options == NULL)
        return JNI_OK;
    memset(&callbacks, 0, sizeof(callbacks));
    callbacks.VMInit = on_ready;
    if ((*jvmti)->SetEventCallbacks(jvmti, &callbacks, (jint)sizeof(callbacks)) != JVMTI_ERROR_NONE ||
        (*jvmti)->SetEventNotificationMode(jvmti, JVMTI_ENABLE, JVMTI_EVENT_VM_INIT, NULL) != JVMTI_ERROR_NONE) {
        free(start_options);
        start_options = NULL;
    }
    return JNI_OK;
}
