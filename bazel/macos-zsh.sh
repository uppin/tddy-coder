#!/bin/sh
# The macOS stand-in for the pinned Linux zsh (`//bazel:zsh`): macOS ships zsh as part of the
# system, so the tests run the system's `/bin/zsh` there.
exec /bin/zsh "$@"
