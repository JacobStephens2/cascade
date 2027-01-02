package page.stephens.cascade.ui

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import page.stephens.cascade.core.AccountSnapshot
import page.stephens.cascade.core.SoundSnapshot
import page.stephens.cascade.core.TimerKind
import page.stephens.cascade.core.TimerOptions
import page.stephens.cascade.sync.syncAvailable

private val PillShape = RoundedCornerShape(percent = 50)
private val CardShape = RoundedCornerShape(14.dp)

@Composable
fun CascadeScreen(viewModel: CascadeViewModel) {
    val snapshot by viewModel.snapshot.collectAsStateWithLifecycle()

    Surface(modifier = Modifier.fillMaxSize(), color = CascadeColors.BgDeep) {
        Box(modifier = Modifier.fillMaxSize()) {
            WaterfallBackdrop(active = snapshot.isPlaying)
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .systemBarsPadding()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp, vertical = 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // Mirror the web's centered 480px shell.
                Column(
                    modifier = Modifier.widthIn(max = 440.dp).fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Header(subtitle = snapshot.subtitle)
                    Spacer(Modifier.height(32.dp))
                    TimerReadout(
                        kind = snapshot.timer.kind,
                        label = snapshot.timer.remainingLabel,
                        progress = snapshot.timer.progress,
                    )
                    Spacer(Modifier.height(32.dp))
                    PlayButton(
                        isPlaying = snapshot.isPlaying,
                        onClick = viewModel::togglePlayback,
                    )
                    Spacer(Modifier.height(32.dp))
                    VolumeSlider(
                        percent = snapshot.volumePercent,
                        isMuted = snapshot.isMuted,
                        onChange = viewModel::setVolume,
                        onToggleMute = viewModel::toggleMute,
                    )
                    Spacer(Modifier.height(24.dp))
                    LiveWaterfallControls(
                        sound = snapshot.sound,
                        onChangeScene = viewModel::setScene,
                    )
                    Spacer(Modifier.height(32.dp))
                    TimerControls(
                        isActive = snapshot.timer.isActive,
                        options = snapshot.timerOptions,
                        onStartPomodoro = viewModel::startPomodoro,
                        onStartSleep = viewModel::startSleepTimer,
                        onStartStopwatch = viewModel::startStopwatch,
                        onCancel = viewModel::cancelTimer,
                    )
                    snapshot.errorMessage?.let {
                        Spacer(Modifier.height(12.dp))
                        Text(
                            text = it,
                            color = CascadeColors.Danger,
                            style = MaterialTheme.typography.bodyMedium,
                            textAlign = TextAlign.Center,
                        )
                    }
                    Spacer(Modifier.height(32.dp))
                    ListeningStats(
                        totalLabel = snapshot.listening.totalLabel,
                        trackingEnabled = snapshot.listening.trackingEnabled,
                        onToggleTracking = viewModel::setListeningTracking,
                    )
                    if (syncAvailable) {
                        Spacer(Modifier.height(28.dp))
                        AccountControls(
                            account = snapshot.account,
                            onRequestSignInLink = viewModel::requestSignInLink,
                            onSubmitSignInLink = viewModel::submitSignInLink,
                            onSignOut = viewModel::signOut,
                            onDeleteData = viewModel::deleteListeningData,
                            onDeleteAccount = viewModel::deleteAccount,
                        )
                    }
                    Spacer(Modifier.height(32.dp))
                    Footer(live = snapshot.sound.live)
                }
            }
        }
    }
}

@Composable
private fun Header(subtitle: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // The web mark is uppercased + tracked + accent-glow via CSS.
        Text(
            text = "CASCADE",
            style = TextStyle(
                color = CascadeColors.Accent,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 0.18.em,
                shadow = Shadow(color = CascadeColors.AccentGlow, blurRadius = 24f),
            ),
            modifier = Modifier.alignByBaseline(),
        )
        Text(
            text = subtitle,
            modifier = Modifier.alignByBaseline(),
            fontSize = 13.sp,
            letterSpacing = 0.04.em,
            color = CascadeColors.InkDim,
        )
    }
}

@Composable
private fun Footer(live: Boolean) {
    val uriHandler = LocalUriHandler.current
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = if (live) "CASCADE · LIVE" else "CASCADE · LOOPED",
            fontSize = 11.sp,
            letterSpacing = 0.18.em,
            color = CascadeColors.InkFaint,
        )
        Spacer(Modifier.width(14.dp))
        Text(
            text = "ARCHITECTURE",
            fontSize = 11.sp,
            letterSpacing = 0.18.em,
            color = CascadeColors.InkFaint,
            modifier = Modifier.clickable {
                uriHandler.openUri("https://cascade.stephens.page/architecture/")
            },
        )
    }
}

@Composable
private fun TimerReadout(kind: TimerKind, label: String, progress: Float) {
    Column(
        modifier = Modifier.fillMaxWidth().heightIn(min = 76.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val name = when (kind) {
            TimerKind.POMODORO -> "Focus session"
            TimerKind.SLEEP -> "Sleep timer"
            TimerKind.STOPWATCH -> "Stopwatch"
            TimerKind.OFF, TimerKind.JUST_COMPLETED -> null
        }
        if (name != null) {
            Text(
                text = name.uppercase(),
                color = CascadeColors.Accent,
                fontSize = 11.sp,
                letterSpacing = 0.22.em,
            )
            Spacer(Modifier.height(8.dp))
        }
        when (kind) {
            TimerKind.OFF -> Text(
                text = "NO TIMER RUNNING",
                color = CascadeColors.InkFaint,
                fontSize = 12.sp,
                letterSpacing = 0.18.em,
            )
            TimerKind.JUST_COMPLETED -> Text(
                text = label,
                color = CascadeColors.Accent,
                fontSize = 22.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = 0.1.em,
            )
            else -> Text(
                text = label,
                style = TextStyle(
                    color = CascadeColors.Ink,
                    fontWeight = FontWeight.Light,
                    fontSize = 52.sp,
                    letterSpacing = 0.04.em,
                    fontFeatureSettings = "tnum",
                ),
                maxLines = 1,
            )
        }
        if (kind == TimerKind.POMODORO || kind == TimerKind.SLEEP) {
            Spacer(Modifier.height(12.dp))
            Box(
                modifier = Modifier
                    .widthIn(max = 240.dp)
                    .fillMaxWidth()
                    .height(2.dp)
                    .clip(RoundedCornerShape(1.dp))
                    .background(CascadeColors.PaperStrong),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress.coerceIn(0f, 1f))
                        .height(2.dp)
                        .background(CascadeColors.Accent),
                )
            }
        }
    }
}

@Composable
private fun PlayButton(isPlaying: Boolean, onClick: () -> Unit) {
    // The web play control is a dark disc inside glowing accent rings, not a
    // filled button. Recreate that: a dashed outer ring that rotates while
    // playing, an inner glow, and a thin accent rim around a faint-lit disc.
    val ringSpin = rememberInfiniteTransition(label = "ring")
    val angle by ringSpin.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(60_000, easing = LinearEasing)),
        label = "angle",
    )
    val rim = if (isPlaying) CascadeColors.Accent else CascadeColors.Accent.copy(alpha = 0.35f)

    Box(
        modifier = Modifier
            .size(200.dp)
            .clip(CircleShape)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        // Dashed outer ring — rotates only while playing.
        Box(
            modifier = Modifier
                .matchParentSize()
                .rotate(if (isPlaying) angle else 0f)
                .drawBehind {
                    val sw = 1.dp.toPx()
                    drawCircle(
                        color = CascadeColors.Accent.copy(alpha = if (isPlaying) 0.28f else 0.12f),
                        radius = size.minDimension / 2f - sw,
                        style = Stroke(
                            width = sw,
                            pathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 14f)),
                        ),
                    )
                },
        )
        if (isPlaying) {
            Box(
                modifier = Modifier
                    .size(180.dp)
                    .background(
                        brush = Brush.radialGradient(
                            colors = listOf(CascadeColors.Accent.copy(alpha = 0.22f), Color.Transparent),
                        ),
                        shape = CircleShape,
                    ),
            )
        }
        Box(
            modifier = Modifier
                .size(172.dp)
                .clip(CircleShape)
                .background(
                    Brush.radialGradient(
                        colors = listOf(Color.White.copy(alpha = 0.08f), Color.Transparent),
                    ),
                )
                .border(1.dp, rim, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            PlayPauseGlyph(isPlaying = isPlaying, tint = CascadeColors.Ink)
        }
    }
}

@Composable
private fun PlayPauseGlyph(isPlaying: Boolean, tint: Color) {
    Canvas(modifier = Modifier.size(46.dp)) {
        if (isPlaying) {
            val barW = size.width * 0.24f
            val gap = size.width * 0.18f
            val h = size.height * 0.72f
            val top = (size.height - h) / 2f
            val corner = CornerRadius(barW * 0.25f)
            drawRoundRect(
                color = tint,
                topLeft = Offset(size.width / 2f - gap / 2f - barW, top),
                size = Size(barW, h),
                cornerRadius = corner,
            )
            drawRoundRect(
                color = tint,
                topLeft = Offset(size.width / 2f + gap / 2f, top),
                size = Size(barW, h),
                cornerRadius = corner,
            )
        } else {
            val w = size.width * 0.6f
            val h = size.height * 0.66f
            val left = (size.width - w) / 2f + size.width * 0.05f
            val top = (size.height - h) / 2f
            val path = androidx.compose.ui.graphics.Path().apply {
                moveTo(left, top)
                lineTo(left + w, size.height / 2f)
                lineTo(left, top + h)
                close()
            }
            drawPath(path, tint)
        }
    }
}

@Composable
private fun VolumeSlider(
    percent: Int,
    isMuted: Boolean,
    onChange: (Int) -> Unit,
    onToggleMute: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Surface(
                    onClick = onToggleMute,
                    shape = CircleShape,
                    color = if (isMuted) CascadeColors.AccentSoft else Color.Transparent,
                    border = BorderStroke(1.dp, if (isMuted) CascadeColors.Accent else CascadeColors.PaperStrong),
                    modifier = Modifier.size(34.dp),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(if (isMuted) "🔇" else "🔊", fontSize = 14.sp)
                    }
                }
                Spacer(Modifier.width(10.dp))
                ControlLabel("Volume")
            }
            Text(
                text = if (isMuted) "MUTED" else "$percent%",
                fontSize = 13.sp,
                letterSpacing = 0.05.em,
                color = CascadeColors.Ink,
            )
        }
        PercentSlider(percent = percent, onChange = onChange)
    }
}

/** The web's slider: a thin line, filled up to a round thumb. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PercentSlider(percent: Int, onChange: (Int) -> Unit, modifier: Modifier = Modifier) {
    Slider(
        value = percent.toFloat(),
        onValueChange = { onChange(it.toInt()) },
        valueRange = 0f..100f,
        modifier = modifier,
        thumb = {
            Box(
                Modifier
                    .size(20.dp)
                    .background(CascadeColors.Ink, CircleShape)
                    .border(2.dp, CascadeColors.Accent, CircleShape),
            )
        },
        track = {
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(4.dp)
                    .clip(PillShape)
                    .background(CascadeColors.PaperStrong),
            ) {
                Box(
                    Modifier
                        .fillMaxWidth(percent / 100f)
                        .height(4.dp)
                        .background(CascadeColors.Accent),
                )
            }
        },
    )
}

/** Shape the live waterfall. */
@Composable
private fun LiveWaterfallControls(
    sound: SoundSnapshot,
    onChangeScene: (SoundSnapshot) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        ControlLabel("Live waterfall")
        Text("Made as you listen.", color = CascadeColors.InkDim, fontSize = 13.sp)
        Spacer(Modifier.height(16.dp))
        SceneSlider("Height", sound.height) { onChangeScene(sound.copy(height = it)) }
        SceneSlider("Distance", sound.distance) { onChangeScene(sound.copy(distance = it)) }
        SceneSlider("Rain", sound.rain) { onChangeScene(sound.copy(rain = it)) }
    }
}

@Composable
private fun SceneSlider(name: String, percent: Int, onChange: (Int) -> Unit) {
    // The slider itself speaks the name and value, so the text above it is
    // hidden from screen readers.
    Row(
        modifier = Modifier.fillMaxWidth().clearAndSetSemantics {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        ControlLabel(name)
        Text(
            text = "$percent%",
            fontSize = 13.sp,
            letterSpacing = 0.05.em,
            color = CascadeColors.Ink,
        )
    }
    PercentSlider(
        percent = percent,
        onChange = onChange,
        modifier = Modifier.semantics {
            contentDescription = name
            stateDescription = "$percent%"
        },
    )
}

@Composable
private fun ListeningStats(
    totalLabel: String,
    trackingEnabled: Boolean,
    onToggleTracking: (Boolean) -> Unit,
) {
    Surface(
        shape = CardShape,
        color = CascadeColors.Paper,
        border = BorderStroke(1.dp, CascadeColors.PaperStrong),
        modifier = Modifier.widthIn(max = 320.dp).fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(18.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = totalLabel,
                fontSize = 26.sp,
                fontWeight = FontWeight.Light,
                letterSpacing = 0.02.em,
                color = if (trackingEnabled) CascadeColors.Ink else CascadeColors.InkFaint,
            )
            Spacer(Modifier.height(4.dp))
            SectionLabel(if (trackingEnabled) "Lifetime listening" else "Tracking paused")
            Spacer(Modifier.height(12.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(
                    checked = trackingEnabled,
                    onCheckedChange = onToggleTracking,
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = CascadeColors.BgDeep,
                        checkedTrackColor = CascadeColors.Accent,
                        checkedBorderColor = CascadeColors.Accent,
                    ),
                )
                Spacer(Modifier.width(10.dp))
                Text("Track my listening time", color = CascadeColors.InkDim, fontSize = 13.sp)
            }
        }
    }
}

/** Ways to start a timer; while one runs, only the way to stop it. */
@Composable
private fun TimerControls(
    isActive: Boolean,
    options: TimerOptions,
    onStartPomodoro: (Int) -> Unit,
    onStartSleep: (Int) -> Unit,
    onStartStopwatch: () -> Unit,
    onCancel: () -> Unit,
) {
    if (isActive) {
        PillChip(text = "Cancel timer", onClick = onCancel)
        return
    }
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        TimerSection("Focus session") {
            options.focusPresets.forEach { preset ->
                PillChip(
                    text = preset.label,
                    solid = true,
                    onClick = { onStartPomodoro(preset.minutes) },
                )
            }
        }
        TimerSection("Sleep timer") {
            options.sleepPresets.forEach { preset ->
                PillChip(text = preset.label, onClick = { onStartSleep(preset.minutes) })
            }
        }
        TimerSection("Stopwatch") {
            PillChip(text = "Start stopwatch", onClick = onStartStopwatch)
        }
        CustomDurationSection(
            options = options,
            onStartPomodoro = onStartPomodoro,
            onStartSleep = onStartSleep,
        )
    }
}

@Composable
private fun TimerSection(title: String, chips: @Composable RowScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(title)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), content = chips)
    }
}

@Composable
private fun CustomDurationSection(
    options: TimerOptions,
    onStartPomodoro: (Int) -> Unit,
    onStartSleep: (Int) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    // false = Focus session, true = Sleep timer.
    var sleepMode by remember { mutableStateOf(false) }
    // null until the user types, so the field shows the core's pre-fill for
    // the chosen mode.
    var typedText by remember { mutableStateOf<String?>(null) }
    val minutesText = typedText
        ?: (if (sleepMode) options.customSleepMinutes else options.customFocusMinutes).toString()

    TimerSection("Custom") {
        PillChip(text = "Custom…", selected = open, onClick = { open = !open })
    }
    if (!open) return
    Surface(
        shape = CardShape,
        color = CascadeColors.Paper,
        border = BorderStroke(1.dp, CascadeColors.PaperStrong),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PillChip(text = "Focus", selected = !sleepMode, onClick = { sleepMode = false; typedText = null })
                PillChip(text = "Sleep", selected = sleepMode, onClick = { sleepMode = true; typedText = null })
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = minutesText,
                    onValueChange = { new ->
                        typedText = new.filter { it.isDigit() }.take(options.maxMinutes.toString().length)
                    },
                    label = { Text("Minutes") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.width(110.dp),
                )
                Button(
                    shape = PillShape,
                    onClick = {
                        // Only a positive whole number crosses; the core clamps the rest.
                        val m = minutesText.toIntOrNull() ?: return@Button
                        if (m > 0) {
                            typedText = null
                            if (sleepMode) onStartSleep(m) else onStartPomodoro(m)
                        }
                    },
                ) {
                    Text(if (sleepMode) "Start sleep timer" else "Start session", fontSize = 13.sp)
                }
            }
        }
    }
}

/** The core holds the account; this renders its snapshot and sends its commands. */
@Composable
private fun AccountControls(
    account: AccountSnapshot,
    onRequestSignInLink: (String) -> Unit,
    onSubmitSignInLink: (String) -> Unit,
    onSignOut: () -> Unit,
    onDeleteData: () -> Unit,
    onDeleteAccount: () -> Unit,
) {
    var email by remember { mutableStateOf("") }
    var link by remember { mutableStateOf("") }
    var showManage by remember { mutableStateOf(false) }
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val signedInLabel = account.signedInLabel
        if (signedInLabel != null) {
            SectionLabel(signedInLabel)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton(onClick = onSignOut) { Text("Sign out") }
                TextButton(onClick = { showManage = !showManage }) { Text("Manage data") }
            }
            if (showManage) {
                TextButton(
                    onClick = onDeleteData,
                    enabled = !account.busy,
                ) { Text("Delete listening data", color = CascadeColors.Danger) }
                TextButton(
                    onClick = onDeleteAccount,
                    enabled = !account.busy,
                ) { Text("Delete account", color = CascadeColors.Danger) }
            }
        } else {
            SectionLabel("Sync across devices")
            Spacer(Modifier.height(6.dp))
            Text(
                "1. Email yourself a link.  2. Paste it back here to sign in.",
                fontSize = 13.sp,
                textAlign = TextAlign.Center,
                color = CascadeColors.InkDim,
            )
            Spacer(Modifier.height(10.dp))
            // Step 1 — request the magic link.
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = email,
                    onValueChange = { email = it },
                    label = { Text("you@example.com") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    text = "Email me a link",
                    selected = true,
                    enabled = !account.busy,
                    onClick = { onRequestSignInLink(email) },
                )
            }
            Spacer(Modifier.height(8.dp))
            // Step 2 — paste the link from the email to finish.
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = link,
                    onValueChange = { link = it },
                    label = { Text("paste the sign-in link") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    text = "Sign in",
                    selected = true,
                    enabled = !account.busy,
                    onClick = { onSubmitSignInLink(link) },
                )
            }
        }
        account.statusLabel?.let {
            Spacer(Modifier.height(8.dp))
            Text(
                it,
                fontSize = 13.sp,
                textAlign = TextAlign.Center,
                color = CascadeColors.InkDim,
            )
        }
    }
}

/** Tiny uppercase tracked label — the web's section-heading / caption type. */
@Composable
private fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text.uppercase(),
        modifier = modifier,
        color = CascadeColors.InkFaint,
        fontSize = 10.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.22.em,
    )
}

/** The tracked capitals beside a slider: the web's control labels. */
@Composable
private fun ControlLabel(text: String) {
    Text(
        text = text.uppercase(),
        color = CascadeColors.InkDim,
        fontSize = 12.sp,
        letterSpacing = 0.16.em,
    )
}

/** Pill button: the web's `.chip` when `solid`, else `.chip--ghost` (accent when selected). */
@Composable
private fun PillChip(
    text: String,
    onClick: () -> Unit,
    selected: Boolean = false,
    solid: Boolean = false,
    enabled: Boolean = true,
) {
    Surface(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier.alpha(if (enabled) 1f else 0.5f),
        shape = PillShape,
        color = if (solid) CascadeColors.Paper else Color.Transparent,
        border = when {
            solid -> null
            selected -> BorderStroke(1.dp, CascadeColors.Accent)
            else -> BorderStroke(1.dp, CascadeColors.PaperStrong)
        },
    ) {
        Text(
            text = text,
            color = when {
                solid -> CascadeColors.Ink
                selected -> CascadeColors.Accent
                else -> CascadeColors.InkDim
            },
            fontSize = 13.sp,
            letterSpacing = 0.06.em,
            maxLines = 1,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 9.dp),
        )
    }
}

/** The web's backdrop: three soft glows over near-black, brighter while playing. */
@Composable
private fun WaterfallBackdrop(active: Boolean) {
    val strength by animateFloatAsState(if (active) 1f else 0.55f, tween(800), label = "glow")
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(CascadeColors.Bg, CascadeColors.BgDeep)))
            .drawBehind {
                // One glow, centred at a share of the screen and stretched to
                // its shape.
                fun glow(color: Color, x: Float, y: Float) {
                    val centre = Offset(size.width * x, size.height * y)
                    val radius = size.width * 0.525f
                    scale(1f, size.height / size.width, centre) {
                        drawCircle(
                            Brush.radialGradient(
                                listOf(color.copy(alpha = color.alpha * 0.55f * strength), Color.Transparent),
                                centre,
                                radius,
                            ),
                            radius,
                            centre,
                        )
                    }
                }
                glow(if (active) Color(0xFF11465F) else Color(0xFF0B2D3D), 0.2f, 0.35f)
                glow(CascadeColors.Accent.copy(alpha = 0.35f), 0.8f, 0.65f)
                glow(Color(0x2EB4EAF8), 0.5f, 0.95f)
            },
    )
}
