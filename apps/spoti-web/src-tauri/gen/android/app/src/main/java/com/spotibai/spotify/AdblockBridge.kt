package com.spotibai.spotify

object AdblockBridge {
    const val ACTION_ALLOW = 0
    const val ACTION_BLOCK = 1
    const val ACTION_REDIRECT_MP4 = 2
    const val ACTION_REDIRECT_MP3 = 3

    @JvmStatic
    external fun checkUrl(
        url: String,
        sourceUrl: String,
        resourceType: String,
        method: String,
    ): Int

    @JvmStatic
    external fun getNoopMedia(kind: Int): ByteArray

    @JvmStatic
    external fun isAllowedTopLevel(url: String): Boolean

    @JvmStatic
    external fun isAuthUrl(url: String): Boolean
}
