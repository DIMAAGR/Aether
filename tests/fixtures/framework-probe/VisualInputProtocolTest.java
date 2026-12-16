import java.io.ByteArrayInputStream;
import java.io.EOFException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

// Host-only framing check. Never load a service, invoke a framework stub or
// include this class in the server DEX. Android effects belong to the M06 pair.
public final class VisualInputProtocolTest {
    public static void main(String[] args) throws Exception {
        Method input = HeadlessServer.class.getDeclaredMethod("visualInput", int.class);
        input.setAccessible(true);
        InputStream original = System.in;
        try {
            System.setIn(new ByteArrayInputStream(new byte[] {'P', 42}));
            if (!(boolean)input.invoke(null, 6) || System.in.read() != 42) {
                throw new AssertionError("withdrawal consumed the next command");
            }
            System.setIn(new ByteArrayInputStream(new byte[0]));
            if ((boolean)input.invoke(null, 6)) throw new AssertionError("EOF was treated as drain");
            for (byte action : new byte[] {0, 1, 4, 5, 9}) {
                System.setIn(new ByteArrayInputStream(new byte[] {action, 'P'}));
                try {
                    input.invoke(null, 6);
                    throw new AssertionError("drain inside truncated packet");
                } catch (InvocationTargetException error) {
                    if (!(error.getCause() instanceof EOFException)) throw error;
                }
            }
        } finally {
            System.setIn(original);
        }
    }
}
