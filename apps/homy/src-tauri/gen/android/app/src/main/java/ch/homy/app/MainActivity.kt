package ch.homy.app

import android.os.Bundle
import android.view.View
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // The page goes up to the screen's edges, but not under what a finger taps at the bottom: a
    // tablet's taskbar, or navigation buttons. The page is told of what is left (its safe area).
    ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { v, insets ->
      val bar = insets.getInsets(WindowInsetsCompat.Type.tappableElement()).bottom
      v.setPadding(0, 0, 0, bar)
      insets.inset(0, 0, 0, bar)
    }
  }
}
