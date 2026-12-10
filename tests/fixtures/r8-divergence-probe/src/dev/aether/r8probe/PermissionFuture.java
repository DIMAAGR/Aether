package dev.aether.r8probe;

import com.android.permission.jarjar.com.android.internal.infra.AndroidFuture;
import com.android.permission.jarjar.com.android.internal.infra.IAndroidFuture;

/** Server for the permission module's IAndroidFuture.Stub, loaded over each module variant. */
public final class PermissionFuture extends IAndroidFuture.Stub {
    public int completions;
    public Object lastFuture = this;

    @Override
    public void complete(AndroidFuture future) {
        completions++;
        lastFuture = future;
    }
}
