#!/usr/bin/env bash
# Packs what a release carries, out of what cargo and Tauri have built.
#
#   tools/pack.sh programs <target> <directory>   the command line with its transports
#   tools/pack.sh window   <target> <directory>   the desktop app
#
# The names are what the installers, `sefy self-update`, the npm wrapper and
# release.toml ask for. The version is the one in Cargo.toml. What is packed is
# looked at first: that it is made for the system its name says. PROFILE=debug
# packs what was built without optimisation, which no release is.
set -euo pipefail

what=$1 target=$2 out=$3
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
built=target/$target/${PROFILE:-release}
mkdir -p "$out"

# archive <name> <files...>: one directory in an archive of the same name, as
# its system has them.
archive() {
	local name=$1
	shift
	rm -rf "$name"
	mkdir "$name"
	cp "$@" LICENSE README.md "$name"
	case $target in
		*-windows-*) 7z a -tzip "$out/$name.zip" "$name" > /dev/null ;;
		*) tar czf "$out/$name.tar.gz" "$name" ;;
	esac
	rm -rf "$name"
}

# The window is started once for its version by whatever puts it in place, and one
# that does not answer is never installed.
answers() {
	APPIMAGE_EXTRACT_AND_RUN=1 "$1" --version | tr -d '\r' | grep -Fx "sefy-gui $version"
}

# for_mac <program> [what is signed, when that is more than the program]
for_mac() {
	test "$(lipo -archs "$1")" = arm64
	# An arm64 program with no signature does not start at all. Nobody's name is on
	# this one: it says only that nothing was changed since it was built. An app is
	# signed whole, or a Mac that fetched it with a browser calls it damaged.
	codesign --verify --strict "${2:-$1}"
}

programs() {
	local suffix= program files=()
	case $target in *-windows-*) suffix=.exe ;; esac
	for program in sefy sefy-plugin-github sefy-plugin-sftp; do
		program=$built/$program$suffix
		case $target in
			# Anything it is linked to is something a machine may not have.
			*-linux-*) file "$program" | grep -E 'static(ally|-pie) linked' ;;
			*-darwin) for_mac "$program" ;;
		esac
		files+=("$program")
	done
	archive "sefy-v$version-$target" "${files[@]}"
}

window() {
	case $target in
		# The program and nothing around it. An installer is a file few machines
		# have seen, which is what makes a security program hold it back.
		*-windows-*)
			answers "$built/sefy-gui.exe"
			archive "sefy-gui-v$version-$target" "$built/sefy-gui.exe"
			;;
		*-linux-*)
			answers "$built/bundle/appimage/sefy_${version}_amd64.AppImage"
			cp "$built/bundle/appimage/sefy_${version}_amd64.AppImage" "$out/"
			;;
		# An .app is a directory; it travels as a tarball, which keeps its layout
		# and the executable bit.
		*-darwin)
			for_mac "$built/bundle/macos/sefy.app/Contents/MacOS/sefy-gui" "$built/bundle/macos/sefy.app"
			# A release can be built on an Intel machine, which cannot start it.
			[ "$(uname -m)" != arm64 ] || answers "$built/bundle/macos/sefy.app/Contents/MacOS/sefy-gui"
			tar czf "$out/sefy_${version}_aarch64.app.tar.gz" -C "$built/bundle/macos" sefy.app
			;;
	esac
}

"$what"
ls -l "$out"
