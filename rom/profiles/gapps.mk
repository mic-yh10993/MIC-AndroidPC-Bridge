# Optional GApps profile. The builder must provide vendor/mic/gapps/gapps.mk.
# No Google binaries or keys are stored in this repository.
$(call inherit-product-if-exists, vendor/mic/gapps/gapps.mk)
PRODUCT_SYSTEM_PROPERTIES += persist.mic.gapps.enabled=1
