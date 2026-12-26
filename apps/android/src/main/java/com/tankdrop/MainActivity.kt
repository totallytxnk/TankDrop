// TankDrop Android MainActivity (Phase 2 scaffold).
//
// DEBUG/EMULATOR NOTES:
// - Emulator host: 10.0.2.2 (use for QR fallback server testing)
// - Cleartext HTTP: enabled in debug manifest; release uses TLS
// - UniFFI bindings: generated from apps/android/tankdrop.udl
//   cargo build --target aarch64-linux-android (requires NDK)
//   uniffi-bindgen generate --language kotlin tankdrop.udl
//
// Minimal screen uses white & blue palette from design-tokens/tokens.json:
//   Surface: #FFFFFF / #F4F8FF / #E8F1FF
//   Brand:   #0A4DA3 / #0F52BA
//   Active:  #2589FF
//   Text:    #081B33

package com.tankdrop

import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Minimal UI wired to tankdrop-core via UniFFI (Phase 2).
        // Foreground service + SAF/MediaStore scoped grants + interface rebinding.
    }
}
