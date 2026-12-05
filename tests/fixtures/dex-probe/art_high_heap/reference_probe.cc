#include <cerrno>
#include <cstdio>
#include <sys/mman.h>

#include "base/aether_heap_arena.h"
#include "lock_word-inl.h"
#include "mirror/object_reference-inl.h"

namespace {

using Reference = art::mirror::HeapReference<uint32_t>;
using Root = art::mirror::CompressedReference<uint32_t>;
using Poisoned = art::mirror::PtrCompression<true, uint32_t>;

static_assert(sizeof(Reference) == 4);
static_assert(sizeof(Root) == 4);
static_assert(sizeof(art::LockWord) == 4);

bool Require(bool condition, const char* label) {
  if (!condition) {
    std::fprintf(stderr, "ART reference probe: %s (errno=%d)\n", label, errno);
  }
  return condition;
}

}  // namespace

extern "C" __attribute__((noinline)) uintptr_t aether_decode_root(uint32_t reference) {
  return reinterpret_cast<uintptr_t>(Root::FromVRegValue(reference).AsMirrorPtr());
}

int main() {
  constexpr size_t page = art::kAetherHeapPageSize;
  constexpr int anonymous = MAP_PRIVATE | MAP_ANONYMOUS;
  if (!Require(art::ReserveAetherHeap(), "reserve")) {
    return 1;
  }
  const uintptr_t base = art::gAetherHeapBase;
  const uintptr_t far = base + art::kAetherHeapSpan - 2 * page;
  auto* first = static_cast<uint32_t*>(
      art::MapAetherHeap(nullptr, page, PROT_READ | PROT_WRITE, anonymous, -1, 0));
  auto* last = static_cast<uint32_t*>(
      art::MapAetherHeap(reinterpret_cast<void*>(far), page,
                         PROT_READ | PROT_WRITE, anonymous, -1, 0));
  if (!Require(base >= art::kAetherHeapSpan && base % art::kAetherHeapSpan == 0,
               "aligned high base") ||
      !Require(first == reinterpret_cast<uint32_t*>(base + page), "first mapped page") ||
      !Require(last == reinterpret_cast<uint32_t*>(far), "last mapped page")) {
    return 1;
  }
  *first = 7;
  *last = 42;
  Root root = Root::FromMirrorPtr(last);
  Reference field = Reference::FromMirrorPtr(first);
  const auto original_bits = static_cast<uint32_t>(far - base);
  if (!Require(root.AsVRegValue() == original_bits && aether_decode_root(original_bits) == far,
               "typed root") ||
      !Require(aether_decode_root(0) == 0 && Poisoned::Decompress(0) == nullptr, "null encoding") ||
      !Require(Poisoned::Compress(last) == 0u - original_bits &&
               Poisoned::Decompress(0u - original_bits) == last, "poisoned reference") ||
      !Require(art::LockWord::FromForwardingAddress(far).ForwardingAddress() == far,
               "forwarding word")) {
    return 1;
  }

  // CAS weak may fail spuriously. Preserve ART's original Atomic<uint32_t> carrier.
  bool exchanged = false;
  for (size_t attempt = 0; attempt < 64 && !exchanged; ++attempt) {
    exchanged = field.CasWeakRelaxed(first, last);
  }
  if (!Require(exchanged && *field.AsMirrorPtr<true>() == 42, "reference CAS") ||
      !Require(!field.CasWeakRelaxed(first, nullptr), "wrong expected reference") ||
      !Require(art::MapAetherHeap(first, page, PROT_READ, anonymous, -1, 0) == MAP_FAILED,
               "reject map over live page") ||
      !Require(art::MapAetherHeap(reinterpret_cast<void*>(base), page, PROT_READ,
                                 anonymous | MAP_FIXED, -1, 0) == MAP_FAILED,
               "reject map over zero guard") ||
      !Require(art::MapAetherHeap(nullptr, page, PROT_READ | PROT_EXEC, anonymous, -1, 0) ==
                   MAP_FAILED && errno == EACCES,
               "deny execution in the arena") ||
      !Require(!art::ReleaseAetherHeap() && errno == EBUSY, "deny release with live pages")) {
    return 1;
  }
  field.Clear();
  root.Clear();
  if (!Require(field.IsNull() && root.IsNull(), "cleared references") ||
      !Require(art::ReclaimAetherHeap(first, page) == 0 && *last == 42, "partial reclaim")) {
    return 1;
  }
  auto* reused = static_cast<uint32_t*>(
      art::MapAetherHeap(first, page, PROT_READ | PROT_WRITE, anonymous, -1, 0));
  if (!Require(reused == first && *reused == 0 && *last == 42, "reuse begins zeroed") ||
      !Require(art::ReclaimAetherHeap(reused, page) == 0 &&
                   art::ReclaimAetherHeap(last, page) == 0 && art::ReleaseAetherHeap(),
               "release owned arena")) {
    return 1;
  }
  std::puts("ART reference probe: root, poison, forwarding, CAS, reclaim = 42");
  return 0;
}
