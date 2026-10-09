#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
base="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/meridian-slides"
id=io.github.exo273.MeridianSlides
mkdir -p "$base/meridian-slides/engines" "$base/applications" "$base/mime/packages" "$HOME/.local/bin"
cp -R engines/assets engines/licenses "$base/meridian-slides/engines/"
if [[ ! -e "$base/meridian-slides/templates/Bienvenida.mslide" ]]; then
  install -Dm644 assets/Bienvenida.mslide "$base/meridian-slides/templates/Bienvenida.mslide"
fi
if [[ ! -e "$base/meridian-slides/templates/Patron.mslide" ]]; then
  install -Dm644 assets/Patron.mslide "$base/meridian-slides/templates/Patron.mslide"
fi
if [[ ! -e "$base/meridian-slides/templates/Ensayo.mslide" ]]; then
  install -Dm644 assets/Ensayo.mslide "$base/meridian-slides/templates/Ensayo.mslide"
fi
if [[ ! -e "$base/meridian-slides/templates/Datos.mslide" ]]; then
  install -Dm644 assets/Datos.mslide "$base/meridian-slides/templates/Datos.mslide"
fi
if [[ ! -e "$base/meridian-slides/templates/Materiales.mslide" ]]; then
  install -Dm644 assets/Materiales.mslide "$base/meridian-slides/templates/Materiales.mslide"
fi
install -Dm644 assets/LICENSE-python-pptx "$base/meridian-slides/licenses/python-pptx"
install -Dm644 meridian-slides.svg "$base/icons/hicolor/scalable/apps/$id.svg"
if [[ -d "$base/icons/TahoeFino/scalable/apps" ]]; then
  install -Dm644 meridian-slides.svg "$base/icons/TahoeFino/scalable/apps/$id.svg"
  gtk-update-icon-cache -f "$base/icons/TahoeFino"
fi
tmp=$(mktemp "$bin.XXXXXX")
install -m755 meridian-slides "$tmp"
mv -f "$tmp" "$bin"
cat >"$base/mime/packages/$id.xml" <<'MIME'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
<mime-type type="application/x-meridian-slides">
<comment>Meridian Slides</comment>
<glob pattern="*.mslide"/><icon name="io.github.exo273.MeridianSlides"/>
</mime-type></mime-info>
MIME
cat >"$base/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Meridian Slides
GenericName=Presentation Editor
GenericName[es]=Editor de presentaciones
Exec="$bin" %F
Icon=$id
Terminal=false
StartupNotify=true
Categories=Office;Presentation;
Keywords=PowerPoint;Impress;presentaciones;slides;diapositivas;
MimeType=application/x-meridian-slides;application/vnd.openxmlformats-officedocument.presentationml.presentation;application/vnd.oasis.opendocument.presentation;
DESKTOP
update-mime-database "$base/mime"
update-desktop-database "$base/applications"
gtk-update-icon-cache -ft "$base/icons/hicolor"
