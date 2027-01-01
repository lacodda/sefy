#!/usr/bin/env bash
# What this build and the published ones make of each other.
#
#   tools/check-published.sh <directory with sefy and its transports>
#
# Two promises can only be checked against programs that are already out:
#
# - a vault goes both ways between this build and the release before it, so two
#   machines that update on different days keep reading each other;
# - a transport and a sefy of any two releases work together: version 1 of the
#   plugin protocol has not changed since it was described.
#
# Nothing of the machine is touched: the vaults, the data directory and the
# remote are in a temporary directory, and every secret is made up.
set -euo pipefail

new=$(cd "$1" && pwd)
repository=lacodda/sefy
# The first release that carried a transport.
first=v0.4.0

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

case "$(uname -s)" in
	Linux) pattern='*x86_64-unknown-linux-*.tar.gz' suffix= ;;
	Darwin) pattern='*aarch64-apple-darwin.tar.gz' suffix= ;;
	*) pattern='*x86_64-pc-windows-msvc.zip' suffix=.exe ;;
esac

# Downloads a release and prints the directory its programs are in.
published() {
	mkdir -p "$work/$1"
	gh release download "$1" --repo "$repository" --pattern "sefy-$1-${pattern#\*}" --dir "$work/$1" >&2
	(
		cd "$work/$1"
		case "$pattern" in
			*.zip) unzip -q ./*.zip ;;
			*) tar -xzf ./*.tar.gz ;;
		esac
	)
	dirname "$(find "$work/$1" -name "sefy$suffix" -type f)"
}

# with <programs> <transports> <vault> <arguments...>: one sefy, and the github
# transport of another release or of its own.
with() {
	local programs=$1 transports=$2 vault=$3
	shift 3
	local data=$work/data
	rm -rf "$data"
	for plugins in "$data/sefy/plugins" "$data/Library/Application Support/sefy/plugins"; do
		mkdir -p "$plugins"
		cp "$transports/sefy-plugin-github$suffix" "$plugins/"
	done
	env -u SEFY_AUTO_SYNC -u SEFY_TRANSPORT -u SEFY_REMOTE_NAME \
		HOME="$data" APPDATA="$data" XDG_DATA_HOME="$data" \
		SEFY_VAULT="$vault" SEFY_AGENT_SOCKET="$work/no-agent" \
		SEFY_GITHUB_REPO="$work/remote.git" \
		GIT_AUTHOR_NAME=check GIT_AUTHOR_EMAIL=check@example.com \
		GIT_COMMITTER_NAME=check GIT_COMMITTER_EMAIL=check@example.com \
		CHECK_PASSWORD='not a real password' \
		"$programs/sefy$suffix" --password-env CHECK_PASSWORD "$@" < /dev/null
}

holds() {
	local said
	said=$(with "$1" "$1" "$2" get "$3" --stdout | tr -d '\r')
	[ "$said" = "$4" ] || { echo "error: $5: $3 reads ${said@Q}, and ${4@Q} was written" >&2; exit 1; }
}

last=$(gh release view --repo "$repository" --json tagName --jq .tagName)
before=$(published "$last")
old=$(published "$first")
echo "this build:      $("$new/sefy$suffix" --version)"
echo "the one before:  $("$before/sefy$suffix" --version)"
echo "the first:       $("$old/sefy$suffix" --version)"

# A vault, there and back.
with "$new" "$new" "$work/ours" init
with "$new" "$new" "$work/ours" add note here --text 'written by this build'
with "$before" "$before" "$work/ours" add note there --text 'written by the one before'
holds "$before" "$work/ours" here 'written by this build' "the release before does not read this build's vault"
holds "$new" "$work/ours" there 'written by the one before' "this build does not read what the release before wrote"
echo "ok  a vault goes both ways between this build and $last"

# A transport and a sefy of two releases, each way round.
exchange() {
	local programs=$1 transports=$2 what=$3
	rm -rf "$work/remote.git" "$work/a" "$work/b"
	git init --quiet --bare "$work/remote.git"
	with "$programs" "$transports" "$work/a" init > /dev/null
	with "$programs" "$transports" "$work/a" add note first --text one > /dev/null
	with "$programs" "$transports" "$work/a" push
	cp "$work/a" "$work/b"
	with "$programs" "$transports" "$work/b" add note second --text two > /dev/null
	with "$programs" "$transports" "$work/b" sync
	with "$programs" "$transports" "$work/a" pull
	holds "$programs" "$work/a" second two "$what"
	echo "ok  $what"
}
exchange "$new" "$old" "this sefy with the transport of $first"
exchange "$old" "$new" "the sefy of $first with this transport"
exchange "$new" "$before" "this sefy with the transport of $last"
exchange "$before" "$new" "the sefy of $last with this transport"
