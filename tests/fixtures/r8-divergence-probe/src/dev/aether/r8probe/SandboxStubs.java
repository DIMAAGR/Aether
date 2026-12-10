package dev.aether.r8probe;

/**
 * Servers for the SDK sandbox module's generated stubs. They implement no AIDL
 * method: the probe only drives transactions the generated Stub answers itself.
 */
public final class SandboxStubs {
    private SandboxStubs() {}

    public static final class Manager extends android.app.sdksandbox.ISdkSandboxManager.Stub {}

    public static final class ToService extends android.app.sdksandbox.ISdkToServiceCallback.Stub {}

    public static final class UnloadSdk extends android.app.sdksandbox.IUnloadSdkCallback.Stub {}

    public static final class ComputeStorage
            extends com.android.sdksandbox.IComputeSdkStorageCallback.Stub {}

    public static final class LoadSdk extends com.android.sdksandbox.ILoadSdkInSandboxCallback.Stub {}

    public static final class SurfacePackage
            extends com.android.sdksandbox.IRequestSurfacePackageFromSdkCallback.Stub {}

    public static final class UnloadSdkInSandbox
            extends com.android.sdksandbox.IUnloadSdkInSandboxCallback.Stub {}
}
