// Compile-only declaration. The build never packages it: at run time the
// class comes from the module dex under test.
package android.app.sdksandbox;

public interface IUnloadSdkCallback extends android.os.IInterface {
    class Stub extends android.os.Binder implements IUnloadSdkCallback {
        public Stub() {}

        @Override
        public android.os.IBinder asBinder() {
            return this;
        }
    }
}
