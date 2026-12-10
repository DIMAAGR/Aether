// Compile-only declaration. The build never packages it: at run time the
// class comes from the module dex under test.
package com.android.sdksandbox;

public interface IRequestSurfacePackageFromSdkCallback extends android.os.IInterface {
    class Stub extends android.os.Binder implements IRequestSurfacePackageFromSdkCallback {
        public Stub() {}

        @Override
        public android.os.IBinder asBinder() {
            return this;
        }
    }
}
