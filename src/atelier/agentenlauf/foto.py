"""Decode the HEIF primary image without carrying EXIF or auxiliary images."""
import json
import sys
import warnings

from PIL import Image
from pillow_heif import register_heif_opener

register_heif_opener(thumbnails=False, depth_images=False)
Image.MAX_IMAGE_PIXELS = 64 * 1024 * 1024
warnings.simplefilter("error", Image.DecompressionBombWarning)
out = json.load(sys.stdin)["ausgabe"]
with Image.open("original", formats=["HEIF"]) as image:
    # libheif already applies HEIF rotation and mirroring for the primary image.
    if image.width * image.height > Image.MAX_IMAGE_PIXELS:
        raise ValueError("Bild ist zu groß für die Anzeige.")
    rgb = image.convert("RGB")
    rgb.info.clear()
    with open(out, "xb") as file:
        rgb.save(file, format="PNG", compress_level=2)
