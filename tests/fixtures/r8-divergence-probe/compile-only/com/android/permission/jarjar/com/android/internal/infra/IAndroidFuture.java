// Compile-only declaration. The build never packages it: at run time the
// class comes from the module dex under test.
package com.android.permission.jarjar.com.android.internal.infra;

public interface IAndroidFuture extends android.os.IInterface {
    void complete(AndroidFuture future) throws android.os.RemoteException;

    abstract class Stub extends android.os.Binder implements IAndroidFuture {
        public Stub() {}

        @Override
        public android.os.IBinder asBinder() {
            return this;
        }
    }
}
