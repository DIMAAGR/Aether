// Android's ColorSpace.Rgb JNI table, transfer function and lifetime are
// retained. GetFloatArrayRegion performs a bounded copy of the 3x3 matrix.
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include "include/core/SkColorSpace.h"

static skcms_Matrix3x3 getNativeXYZMatrix(JNIEnv* env, jfloatArray xyzD50) {
    float values[9] = {};
    env->GetFloatArrayRegion(xyzD50, 0, 9, values);
    skcms_Matrix3x3 matrix;
    for (int row = 0; row < 3; ++row)
        for (int column = 0; column < 3; ++column)
            matrix.vals[row][column] = values[column * 3 + row];
    return matrix;
}

#include "rgb-jni.inc"

bool register_color_space(JNIEnv* env) {
    return jniRegisterNativeMethods(env, "android/graphics/ColorSpace$Rgb$Native",
                                    gColorSpaceRgbMethods, 2) == 0 && !env->ExceptionCheck();
}
