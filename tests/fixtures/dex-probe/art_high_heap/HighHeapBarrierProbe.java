import java.lang.ref.WeakReference;
import java.util.concurrent.atomic.AtomicReferenceArray;

/**
 * Referências gravadas depois de uma coleta, em objetos que já foram movidos
 * ou que vivem fora do espaço móvel, sobrevivem às coletas seguintes.
 *
 * Cada gravação de referência passa pela barreira de escrita do ART, que marca
 * a carta do objeto de destino. Os destinos cobrem campos estáticos (Class no
 * espaço não móvel), campos e arrays de objetos já movidos, arraycopy e CAS.
 */
public final class HighHeapBarrierProbe {
    private static final int ROUNDS = 4;
    private static final int SLOTS = 64;
    private static volatile Node staticRoot;
    private static Node[] staticArray;

    private static final class Node {
        final int value;
        Node next;
        Object payload;

        Node(int value) {
            this.value = value;
        }
    }

    private static void require(boolean condition, String description) {
        if (!condition) {
            throw new AssertionError(description);
        }
    }

    private static int garbage(int seed) {
        Node head = null;
        for (int i = 0; i < 20000; i++) {
            Node node = new Node(seed + i);
            node.next = head;
            head = node;
        }
        return head.value;
    }

    private static WeakReference<Node> unreachable() {
        return new WeakReference<>(new Node(-1));
    }

    private static long check(Node old, Object[] array, AtomicReferenceArray<Node> atomic, int rounds) {
        long sum = 0;
        Node cursor = old.next;
        for (int round = rounds - 1; round >= 0; round--) {
            require(cursor != null && cursor.value == 1000 + round, "old-to-new field");
            require(cursor.payload instanceof int[] && ((int[]) cursor.payload)[0] == round, "payload");
            sum = sum * 31 + cursor.value;
            cursor = cursor.next;
        }
        require(cursor == null, "chain end");
        for (int round = 0; round < rounds; round++) {
            Node slot = (Node) array[round];
            require(slot != null && slot.value == 2000 + round, "reference array");
            require(array[SLOTS / 2 + round] == slot, "arraycopy");
            require(atomic.get(round).value == 3000 + round, "CAS");
            require(staticArray[round].value == 4000 + round, "static array");
            sum = sum * 31 + slot.value + atomic.get(round).value + staticArray[round].value;
        }
        require(staticRoot.value == 5000 + rounds - 1, "static field");
        return sum * 31 + staticRoot.value;
    }

    public static void main(String[] args) {
        Node old = new Node(0);
        Object[] array = new Object[SLOTS];
        AtomicReferenceArray<Node> atomic = new AtomicReferenceArray<>(SLOTS);
        staticArray = new Node[SLOTS];
        int identity = System.identityHashCode(old);
        WeakReference<Node> cleared = unreachable();
        WeakReference<Node> kept = new WeakReference<>(old);
        long sum = 0;

        for (int round = 0; round < ROUNDS; round++) {
            garbage(round);
            System.gc();
            Node link = new Node(1000 + round);
            link.payload = new int[] {round};
            link.next = old.next;
            old.next = link;
            array[round] = new Node(2000 + round);
            System.arraycopy(array, round, array, SLOTS / 2 + round, 1);
            require(atomic.compareAndSet(round, null, new Node(3000 + round)), "CAS null");
            require(!atomic.compareAndSet(round, null, old), "CAS mismatch");
            staticArray[round] = new Node(4000 + round);
            staticRoot = new Node(5000 + round);
            sum = check(old, array, atomic, round + 1);
        }
        System.gc();
        require(check(old, array, atomic, ROUNDS) == sum, "after last GC");
        require(System.identityHashCode(old) == identity, "identity");
        require(kept.get() == old && cleared.get() == null, "weak references");
        System.out.println("heap barriers: statics, fields, arrays, arraycopy, CAS, weak, "
                + (ROUNDS + 1) + " GCs = " + sum);
    }
}
