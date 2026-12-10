// Compile-only declaration. The build never packages it: at run time the
// class comes from the module dex under test.
package android.app.sdksandbox;

public interface ISdkToServiceCallback extends android.os.IInterface {
    class Stub extends android.os.Binder implements ISdkToServiceCallback {
        public Stub() {}

        @Override
        public android.os.IBinder asBinder() {
            return this;
        }
    }
}
