package ch.homy.photos

import android.content.Context
import android.provider.MediaStore
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit

/** Runs a backup in the background when Android allows (Wi-Fi, charging, as the member chose). */
class BackupWorker(ctx: Context, params: WorkerParameters) : Worker(ctx, params) {
    override fun doWork(): Result {
        Engine.run(applicationContext, false)
        // A run started by new photos waits for the next ones.
        if (tags.contains(NEW_MEDIA)) Scheduler.watchNewMedia(applicationContext)
        return Result.success()
    }

    companion object {
        const val PERIODIC = "homy-photo-backup"
        const val NEW_MEDIA = "homy-photo-backup-new"
    }
}

object Scheduler {
    private fun constraints(c: BackupConfig) = Constraints.Builder()
        .setRequiredNetworkType(if (c.wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
        .setRequiresCharging(c.chargingOnly)

    /** Back up every hour and when new photos arrive; or stop, when backup is off. */
    fun schedule(ctx: Context) {
        val wm = WorkManager.getInstance(ctx)
        val config = Store.loadConfig(ctx)
        if (config == null) {
            wm.cancelUniqueWork(BackupWorker.PERIODIC)
            wm.cancelUniqueWork(BackupWorker.NEW_MEDIA)
            return
        }
        val periodic = PeriodicWorkRequestBuilder<BackupWorker>(1, TimeUnit.HOURS)
            .setConstraints(constraints(config).build())
            .build()
        wm.enqueueUniquePeriodicWork(BackupWorker.PERIODIC, ExistingPeriodicWorkPolicy.UPDATE, periodic)
        watchNewMedia(ctx)
    }

    fun watchNewMedia(ctx: Context) {
        val config = Store.loadConfig(ctx) ?: return
        val req = OneTimeWorkRequestBuilder<BackupWorker>()
            .addTag(BackupWorker.NEW_MEDIA)
            .setConstraints(
                constraints(config)
                    .addContentUriTrigger(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, true)
                    .addContentUriTrigger(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true)
                    .setTriggerContentUpdateDelay(30, TimeUnit.SECONDS)
                    .build(),
            )
            .build()
        WorkManager.getInstance(ctx).enqueueUniqueWork(BackupWorker.NEW_MEDIA, ExistingWorkPolicy.REPLACE, req)
    }
}
