// Probe only our disposable identifier. Do not query a wildcard or request UI.
#include <CoreFoundation/CoreFoundation.h>
#include <Security/Security.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    CFUUIDRef id = CFUUIDCreate(NULL);
    CFStringRef account = CFUUIDCreateString(NULL, id);
    CFRelease(id);
    if (!account) return 1;
    const void *fields[] = {kSecClass, kSecAttrService, kSecAttrAccount,
                           kSecUseDataProtectionKeychain, kSecAttrSynchronizable};
    const void *values[] = {kSecClassGenericPassword, CFSTR("org.aether.keystore.custody-probe"),
                            account, kCFBooleanTrue, kCFBooleanFalse};
    CFDictionaryRef query = CFDictionaryCreate(NULL, fields, values, 5,
                  &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFRelease(account);
    CFMutableDictionaryRef entry = CFDictionaryCreateMutableCopy(NULL, 0, query);
    // Public marker only, no key material.
    CFDataRef marker = CFDataCreate(NULL, (const UInt8 *)"aether", 6);
    CFDictionarySetValue(entry, kSecAttrAccessible, kSecAttrAccessibleWhenUnlockedThisDeviceOnly);
    CFDictionarySetValue(entry, kSecValueData, marker);
    OSStatus result = SecItemAdd(entry, NULL);
    CFRelease(entry);
    printf("add=%d\n", result);
    int ok = 0;
    if (result == errSecSuccess) {
        CFMutableDictionaryRef fetch = CFDictionaryCreateMutableCopy(NULL, 0, query);
        CFDictionarySetValue(fetch, kSecReturnData, kCFBooleanTrue);
        CFTypeRef found = NULL;
        OSStatus read = SecItemCopyMatching(fetch, &found);
        CFRelease(fetch);
        OSStatus removed = SecItemDelete(query);
        OSStatus after = SecItemCopyMatching(query, NULL);
        printf("read=%d delete=%d after=%d\n", read, removed, after);
        ok = read == errSecSuccess && found && CFEqual(marker, found)
             && removed == errSecSuccess && after == errSecItemNotFound;
        if (found) CFRelease(found);
    }
    CFRelease(marker);
    CFRelease(query);
    return ok ? 0 : 1;
}
