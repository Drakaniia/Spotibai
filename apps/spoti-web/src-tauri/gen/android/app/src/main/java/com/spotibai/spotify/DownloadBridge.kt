package com.spotibai.spotify

object DownloadBridge {
    @JvmStatic
    external fun sendCommand(cmdJson: String)

    @JvmStatic
    external fun resolveAudioPath(videoId: String): String
}
