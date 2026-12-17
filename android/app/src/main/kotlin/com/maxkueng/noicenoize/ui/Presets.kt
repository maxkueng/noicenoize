package com.maxkueng.noicenoize.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.maxkueng.noicenoize.NoiseActions
import com.maxkueng.noicenoize.NoiseState
import com.maxkueng.noicenoize.R

/** The built-in presets, the user's own, and saving the current sound as one. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Presets(state: NoiseState, actions: NoiseActions) {
    var saving by rememberSaveable { mutableStateOf(false) }
    var deleting by rememberSaveable { mutableStateOf<String?>(null) }

    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (preset in state.presets) {
            if (preset.builtin) {
                FilterChip(
                    selected = preset.current,
                    onClick = { actions.loadPreset(preset.name) },
                    label = { Text(preset.name) },
                    leadingIcon = if (preset.current) {
                        { ChipIcon(R.drawable.ic_check, FilterChipDefaults.IconSize) }
                    } else {
                        null
                    },
                )
            } else {
                InputChip(
                    selected = preset.current,
                    onClick = { actions.loadPreset(preset.name) },
                    label = { Text(preset.name) },
                    trailingIcon = {
                        IconButton(
                            onClick = { deleting = preset.name },
                            Modifier.size(InputChipDefaults.IconSize + 6.dp),
                        ) {
                            ChipIcon(
                                R.drawable.ic_close,
                                InputChipDefaults.IconSize,
                                stringResource(R.string.preset_delete),
                            )
                        }
                    },
                )
            }
        }
        AssistChip(
            onClick = { saving = true },
            label = { Text(stringResource(R.string.preset_save)) },
            leadingIcon = { ChipIcon(R.drawable.ic_add, AssistChipDefaults.IconSize) },
        )
    }

    if (saving) {
        SavePresetDialog(
            onSave = {
                actions.savePreset(it)
                saving = false
            },
            onDismiss = { saving = false },
        )
    }
    deleting?.let { name ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text(stringResource(R.string.preset_delete_title, name)) },
            confirmButton = {
                TextButton(onClick = {
                    actions.deletePreset(name)
                    deleting = null
                }) {
                    Text(stringResource(R.string.preset_delete))
                }
            },
            dismissButton = {
                TextButton(onClick = { deleting = null }) { Text(stringResource(R.string.cancel)) }
            },
        )
    }
}

@Composable
private fun ChipIcon(drawable: Int, size: androidx.compose.ui.unit.Dp, description: String? = null) {
    Icon(painterResource(drawable), description, Modifier.size(size))
}

@Composable
private fun SavePresetDialog(onSave: (String) -> Unit, onDismiss: () -> Unit) {
    var name by rememberSaveable { mutableStateOf("") }
    val named = name.isNotBlank()
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.preset_save_title)) },
        text = {
            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                Modifier.fillMaxWidth().focusRequester(focus),
                label = { Text(stringResource(R.string.preset_name)) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(
                    capitalization = KeyboardCapitalization.Sentences,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(onDone = { if (named) onSave(name) }),
            )
        },
        confirmButton = {
            TextButton(onClick = { onSave(name) }, enabled = named) {
                Text(stringResource(R.string.save))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) }
        },
    )
}
