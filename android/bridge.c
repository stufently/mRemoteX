#include <jni.h>
#include <string.h>

extern char *mrx_call(const void *, size_t, const void *, size_t);
extern void mrx_free(char *);

JNIEXPORT jbyteArray JNICALL Java_io_mremotex_Main_request(JNIEnv *env, jclass cls, jbyteArray input,
                                                           jbyteArray extra) {
    jsize n = (*env)->GetArrayLength(env, input);
    jsize m = extra ? (*env)->GetArrayLength(env, extra) : 0;
    jbyte *args = (*env)->GetByteArrayElements(env, input, NULL);
    if (!args) return NULL;
    jbyte *file = m ? (*env)->GetByteArrayElements(env, extra, NULL) : NULL;
    char *result = (!m || file) ? mrx_call(args, n, file, m) : NULL;
    if (file) (*env)->ReleaseByteArrayElements(env, extra, file, JNI_ABORT);
    memset(args, 0, n);
    (*env)->ReleaseByteArrayElements(env, input, args, 0);
    if (!result) return NULL;
    jsize length = (jsize)strlen(result);
    jbyteArray reply = (*env)->NewByteArray(env, length);
    if (reply) (*env)->SetByteArrayRegion(env, reply, 0, length, (jbyte *)result);
    mrx_free(result);
    return reply;
}
