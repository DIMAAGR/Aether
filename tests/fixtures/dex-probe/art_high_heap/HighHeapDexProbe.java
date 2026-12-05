import java.lang.ref.WeakReference;
import java.util.concurrent.atomic.AtomicReference;

public final class HighHeapDexProbe {
    private static final int PRIMITIVE = 0x80004000;
    private static volatile Node root;

    private static final class Node {
        final int value;
        Node next;

        Node(int value) {
            this.value = value;
        }
    }

    private static void require(boolean condition, String description) {
        if (!condition) {
            throw new AssertionError(description);
        }
    }

    private static void allocateTransientGraph() {
        Node head = null;
        for (int i = 0; i < 40000; i++) {
            Node node = new Node(i);
            node.next = head;
            head = node;
        }
        require(head.next.value == 39998, "transient graph");
    }

    public static void main(String[] args) {
        Node first = new Node(7);
        Node last = new Node(42);
        Node[] objects = {null, first, last};
        int[] primitives = {0, PRIMITIVE, -1};
        AtomicReference<Node> atomic = new AtomicReference<>();
        WeakReference<Node> weak = new WeakReference<>(last);
        root = first;
        first.next = last;
        int identity = System.identityHashCode(last);

        require(first.next == last && objects[0] == null, "field and null");
        require(atomic.compareAndSet(null, first), "atomic null");
        require(!atomic.compareAndSet(last, null), "atomic mismatched reference");
        allocateTransientGraph();
        System.gc();

        require(root.next == last && weak.get() == last, "live roots after GC");
        require(objects[1] == root && objects[2] == root.next, "reference array after GC");
        require(System.identityHashCode(weak.get()) == identity, "identity after GC");
        require(primitives[1] == PRIMITIVE && primitives[2] == -1, "primitive array");
        require(atomic.compareAndSet(root, root.next) && atomic.get().value == 42, "atomic update");
        root = null;
        System.out.println("heap dex: null, fields, arrays, primitives, CAS, roots = 42");
    }
}
