# Aether M05: build/make/target/product/module_arm64.mk from android-15.0.0_r1,
# with the module_common.mk assignments inlined except the switch that builds
# the SDK from source whenever frameworks/base/Android.bp exists. A partial
# checkout then compiles system_current against prebuilts/sdk, as tapas does.
$(call inherit-product, $(SRC_TARGET_DIR)/product/build_variables.mk)
$(call inherit-product, $(SRC_TARGET_DIR)/product/default_art_config.mk)
$(call inherit-product, $(SRC_TARGET_DIR)/product/languages_default.mk)
$(call inherit-product, $(SRC_TARGET_DIR)/product/cfi-common.mk)
$(call inherit-product, $(SRC_TARGET_DIR)/product/memtag-common.mk)

PRODUCT_SHIPPING_API_LEVEL := 29
PRODUCT_MODULE_BUILD_FROM_SOURCE := true
PRODUCT_BRAND := Android

$(call inherit-product, $(SRC_TARGET_DIR)/product/core_64_bit.mk)

PRODUCT_NAME := aether_m05_arm64
PRODUCT_DEVICE := module_arm64

PRODUCT_NO_BIONIC_PAGE_SIZE_MACRO := true
PRODUCT_MAX_PAGE_SIZE_SUPPORTED := 16384
