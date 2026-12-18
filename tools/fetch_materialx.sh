#!/bin/sh
# Fetches the MaterialX files `webgpu_loader_materialx` reads (TRS47): the
# twelve StandardSurface examples three's page loads from MaterialX's `main`
# branch, and the ten images they name, at one pinned commit, into
# $MATERIALX_DIR (default ~/src/vendor/MaterialX) in the repository's own
# layout. MaterialX is Apache-2.0 (Academy Software Foundation); nothing of
# it is committed here.
set -eu
REV=0cea7c652bf29b85401724e179c798a15dfa7389
DIR="${MATERIALX_DIR:-$HOME/src/vendor/MaterialX}"
BASE="https://raw.githubusercontent.com/AcademySoftwareFoundation/MaterialX/$REV"
SAMPLES="brass_tiled brick_procedural carpaint chrome copper gold jade marble_solid metal_brushed plastic velvet wood_tiled"
IMAGES="brass_color brass_roughness brick_base_gray brick_dirt_mask brick_mask brick_normal brick_roughness brick_variation_mask wood_color wood_roughness"
fetch() {
	[ -s "$DIR/$1" ] && return 0
	mkdir -p "$(dirname "$DIR/$1")"
	curl -fsSL --retry 3 -o "$DIR/$1.part" "$BASE/$1"
	mv "$DIR/$1.part" "$DIR/$1"
}
for s in $SAMPLES; do fetch "resources/Materials/Examples/StandardSurface/standard_surface_$s.mtlx"; done
for i in $IMAGES; do fetch "resources/Images/$i.jpg"; done
echo "$REV" > "$DIR/.trs-rev"
echo "MaterialX $REV in $DIR"
