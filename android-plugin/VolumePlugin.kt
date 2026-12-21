package com.cypherdev.spotblockad

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.provider.Settings
import android.util.Log
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@InvokeArg
class MuteArgs {
    var mute: Boolean? = null
}

/**
 * Plugin de contrôle du volume média Android.
 *
 * Stratégie : on mémorise le volume courant avant de couper le son (volume 0),
 * puis on le restaure exactement à la fin de la publicité. L'utilisateur ne
 * perd jamais son réglage de volume.
 */
@TauriPlugin
class VolumePlugin(private val activity: Activity) : Plugin(activity) {

    private var savedVolume: Int = -1

    @Command
    fun setMute(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(MuteArgs::class.java)
            val mute = args.mute ?: false
            val am = activity.getSystemService(Context.AUDIO_SERVICE) as AudioManager

            if (mute) {
                if (savedVolume == -1) {
                    savedVolume = am.getStreamVolume(AudioManager.STREAM_MUSIC)
                    am.setStreamVolume(AudioManager.STREAM_MUSIC, 0, 0)
                    Log.i("SpotBlockAd", "pub détectée : volume $savedVolume -> 0")
                }
            } else {
                if (savedVolume != -1) {
                    am.setStreamVolume(AudioManager.STREAM_MUSIC, savedVolume, 0)
                    Log.i("SpotBlockAd", "musique revenue : volume restauré à $savedVolume")
                    savedVolume = -1
                }
            }
            invoke.resolve()
        } catch (e: Exception) {
            Log.e("SpotBlockAd", "setMute error", e)
            invoke.reject("setMute failed: ${e.message}")
        }
    }

    /**
     * Ouvre les paramètres « DNS privé » d'Android (Android 9+).
     * L'utilisateur y saisit un nom d'hôte DNS-over-TLS gratuit filtrant les
     * pubs (ex: dns.adguard-dns.com) — protection système, sans VPN, sans root.
     */
    @Command
    fun openPrivateDnsSettings(invoke: Invoke) {
        try {
            var started = false
            try {
                val intent = Intent("android.settings.PRIVATE_DNS_SETTINGS")
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                activity.startActivity(intent)
                started = true
            } catch (e: Exception) {
                Log.w("SpotBlockAd", "PRIVATE_DNS_SETTINGS indisponible, fallback Settings")
            }
            if (!started) {
                val intent = Intent(Settings.ACTION_SETTINGS)
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                activity.startActivity(intent)
            }
            invoke.resolve()
        } catch (e: Exception) {
            Log.e("SpotBlockAd", "openPrivateDnsSettings error", e)
            invoke.reject("openPrivateDnsSettings failed: ${e.message}")
        }
    }
}
