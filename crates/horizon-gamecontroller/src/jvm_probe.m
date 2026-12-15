// Only compiled for opt-in device builds with an iOS Zero JRE.
#import <Foundation/Foundation.h>
#include <dlfcn.h>
#include <jni.h>
#include <string.h>
#include <stdlib.h>

// Run on a dedicated native thread, never the UIKit or rendering thread.
// A successful VM remains resident. Never attempt a second VM in this process.
int hp_probe_jvm(void) {
    @autoreleasepool {
        NSString *root = [NSBundle.mainBundle.bundlePath stringByAppendingPathComponent:@"JavaHome"];
        NSString *path = [root stringByAppendingPathComponent:@"lib/zero/libjvm.dylib"];
        void *library = dlopen(path.fileSystemRepresentation, RTLD_NOW | RTLD_GLOBAL);
        if (!library) return -1;
        typedef jint (JNICALL *CreateVM)(JavaVM **, void **, void *);
        CreateVM create = (CreateVM)dlsym(library, "JNI_CreateJavaVM");
        if (!create) return -2;
        NSString *home = [@"-Djava.home=" stringByAppendingString:root];
        NSString *temp = [@"-Djava.io.tmpdir=" stringByAppendingString:NSTemporaryDirectory()];
        JavaVMOption options[] = {{"-Xint",NULL},{"-Xms8m",NULL},{"-Xmx64m",NULL},
            {"-XX:+UseSerialGC",NULL},{"-XX:-UsePerfData",NULL},{"-Xrs",NULL},
            {(char *)home.UTF8String,NULL},{(char *)temp.UTF8String,NULL}};
        JavaVMInitArgs args = {JNI_VERSION_1_8, sizeof(options)/sizeof(*options), options, JNI_FALSE};
        JavaVM *vm = NULL;
        JNIEnv *env = NULL;
        if (create(&vm, (void **)&env, &args) != JNI_OK || !vm || !env) return -3;
        int result = -4;
        jclass integer = (*env)->FindClass(env, "java/lang/Integer");
        if (integer) {
            jmethodID method = (*env)->GetStaticMethodID(env,integer,"bitCount","(I)I");
            if (method && (*env)->CallStaticIntMethod(env,integer,method,(jint)0x55) == 4) {
                jclass system = (*env)->FindClass(env,"java/lang/System");
                jmethodID get = system ? (*env)->GetStaticMethodID(env,system,"getProperty","(Ljava/lang/String;)Ljava/lang/String;") : NULL;
                jstring key = get ? (*env)->NewStringUTF(env,"java.specification.version") : NULL;
                jstring version = key ? (jstring)(*env)->CallStaticObjectMethod(env,system,get,key) : NULL;
                const char *text = version ? (*env)->GetStringUTFChars(env,version,NULL) : NULL;
                if (text) {
                    int major = atoi(strncmp(text,"1.",2) == 0 ? text+2 : text);
                    if (major >= 8) result = major;
                    (*env)->ReleaseStringUTFChars(env,version,text);
                }
            }
        }
        if ((*env)->ExceptionCheck(env)) { (*env)->ExceptionClear(env); result = -4; }
        (*vm)->DetachCurrentThread(vm);
        return result;
    }
}
