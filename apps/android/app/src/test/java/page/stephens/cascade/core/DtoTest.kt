package page.stephens.cascade.core

import org.junit.Assert.assertEquals
import org.junit.Test

/** The JSON the live waterfall adds, as `cascade-core` reads and writes it. */
class DtoTest {
    private fun wire(command: Command) = cascadeJson.encodeToString(Command.serializer(), command)

    @Test
    fun soundCommands() {
        assertEquals("""{"type":"setLiveSound","live":true}""", wire(Command.SetLiveSound(true)))
        assertEquals(
            """{"type":"setScene","height":70,"distance":20,"rain":5}""",
            wire(Command.SetScene(height = 70, distance = 20, rain = 5)),
        )
    }

    @Test
    fun soundEffect() {
        assertEquals(
            Effect.SetSound(live = true, height = 0.7f, distance = 0.2f, rain = 0f),
            cascadeJson.decodeFromString<Effect>(
                """{"type":"setSound","live":true,"height":0.7,"distance":0.2,"rain":0.0}""",
            ),
        )
    }
}
