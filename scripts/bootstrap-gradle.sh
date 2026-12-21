#!/usr/bin/env bash
set -euo pipefail

VERSION="9.7.1"
SHA256="acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a"
CACHE_ROOT="${FUTR_GRADLE_CACHE:-${HOME}/.cache/futr-gradle}"
DIST_DIR="${CACHE_ROOT}/gradle-${VERSION}"
GRADLE_BIN="${DIST_DIR}/bin/gradle"

if [[ ! -x "${GRADLE_BIN}" ]]; then
  for command_name in curl unzip sha256sum; do
    command -v "${command_name}" >/dev/null 2>&1 || {
      echo "Missing required command: ${command_name}" >&2
      exit 1
    }
  done
  mkdir -p "${CACHE_ROOT}"
  TMP_DIR="$(mktemp -d "${CACHE_ROOT}/download.XXXXXX")"
  trap 'rm -rf "${TMP_DIR}"' EXIT
  ARCHIVE="${TMP_DIR}/gradle-${VERSION}-bin.zip"
  echo "Downloading Gradle ${VERSION}..."
  curl --fail --location --retry 3 \
    "https://services.gradle.org/distributions/gradle-${VERSION}-bin.zip" \
    --output "${ARCHIVE}"
  echo "${SHA256}  ${ARCHIVE}" | sha256sum --check --status || {
    echo "Gradle distribution checksum verification failed." >&2
    exit 1
  }
  unzip -q "${ARCHIVE}" -d "${TMP_DIR}"
  mv "${TMP_DIR}/gradle-${VERSION}" "${DIST_DIR}"
  rm -rf "${TMP_DIR}"
  trap - EXIT
fi

exec "${GRADLE_BIN}" "$@"
