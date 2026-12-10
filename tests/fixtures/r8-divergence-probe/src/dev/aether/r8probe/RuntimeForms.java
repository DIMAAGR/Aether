package dev.aether.r8probe;

import java.util.AbstractList;
import java.util.AbstractSet;
import java.util.Iterator;
import java.util.List;
import java.util.Set;

/**
 * The two call forms that differ between the module builds: javac emits
 * invoke-interface for the List and Set receivers and invoke-virtual on Object
 * for the third method. build.sh checks both forms in the dex.
 */
final class RuntimeForms {
    private RuntimeForms() {}

    static boolean viaList(List<?> receiver, Object other) {
        return receiver.equals(other);
    }

    static boolean viaSet(Set<?> receiver, Object other) {
        return receiver.equals(other);
    }

    static boolean viaObject(Object receiver, Object other) {
        return receiver.equals(other);
    }

    /** Delegates to AbstractList and counts how often the override runs. */
    static final class CountingList extends AbstractList<String> {
        final List<String> items;
        int calls;

        CountingList(List<String> items) {
            this.items = items;
        }

        @Override
        public String get(int index) {
            return items.get(index);
        }

        @Override
        public int size() {
            return items.size();
        }

        @Override
        public boolean equals(Object other) {
            calls++;
            return super.equals(other);
        }

        @Override
        public int hashCode() {
            return super.hashCode();
        }
    }

    /** Answers true to every comparison, so only its own override can produce the result. */
    static final class OddList extends AbstractList<String> {
        int calls;

        @Override
        public String get(int index) {
            throw new IndexOutOfBoundsException();
        }

        @Override
        public int size() {
            return 0;
        }

        @Override
        public boolean equals(Object other) {
            calls++;
            return true;
        }

        @Override
        public int hashCode() {
            return 0;
        }
    }

    static final class CountingSet extends AbstractSet<String> {
        final Set<String> items;
        int calls;

        CountingSet(Set<String> items) {
            this.items = items;
        }

        @Override
        public Iterator<String> iterator() {
            return items.iterator();
        }

        @Override
        public int size() {
            return items.size();
        }

        @Override
        public boolean equals(Object other) {
            calls++;
            return super.equals(other);
        }

        @Override
        public int hashCode() {
            return super.hashCode();
        }
    }

    static final class OddSet extends AbstractSet<String> {
        int calls;

        @Override
        public Iterator<String> iterator() {
            return java.util.Collections.emptyIterator();
        }

        @Override
        public int size() {
            return 0;
        }

        @Override
        public boolean equals(Object other) {
            calls++;
            return true;
        }

        @Override
        public int hashCode() {
            return 0;
        }
    }
}
